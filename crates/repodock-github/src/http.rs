use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use repodock_core::error::{AppError, AppResult};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Patch,
    Put,
    Delete,
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub json_body: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: String,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        let lower = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == lower)
            .map(|(_, v)| v.as_str())
    }

    pub fn json<T: serde::de::DeserializeOwned>(&self) -> AppResult<T> {
        serde_json::from_str(&self.body)
            .map_err(|e| AppError::Validation(format!("解析 GitHub API 响应失败: {e}")))
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn parse_api_error(&self) -> AppError {
        let msg = serde_json::from_str::<Value>(&self.body)
            .ok()
            .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| self.body.chars().take(240).collect());
        if self.status == 401 {
            AppError::PermissionDenied(format!("认证无效或令牌已过期: {msg}"))
        } else if self.status == 403 {
            let remaining = self.header("x-ratelimit-remaining");
            if remaining == Some("0") || msg.to_ascii_lowercase().contains("rate limit") {
                AppError::Conflict(format!("触发 GitHub API 频率限制，请稍后重试: {msg}"))
            } else {
                AppError::PermissionDenied(format!("权限不足 (403): {msg}"))
            }
        } else if self.status == 429 {
            AppError::Conflict(format!("触发 GitHub API 二次限流 (429): {msg}"))
        } else if self.status == 404 {
            AppError::NotFound(format!("远程仓库或资源不存在 (404): {msg}"))
        } else if self.status == 422 {
            AppError::Validation(format!("GitHub 参数校验失败 (422): {msg}"))
        } else {
            AppError::Filesystem(format!("GitHub API 请求失败 ({}): {msg}", self.status))
        }
    }
}

#[async_trait]
pub trait HttpTransport: Send + Sync {
    async fn send(&self, req: HttpRequest) -> AppResult<HttpResponse>;
}

/// Sends an HTTP request and retries once automatically on transient 429 / Retry-After <= 3s.
pub async fn send_with_rate_limit_retry(
    transport: &Arc<dyn HttpTransport>,
    req: HttpRequest,
) -> AppResult<HttpResponse> {
    let resp = transport.send(req.clone()).await?;
    if resp.status == 429 {
        if let Some(wait_s) = resp
            .header("retry-after")
            .and_then(|s| s.trim().parse::<u64>().ok())
        {
            if wait_s <= 3 {
                tokio::time::sleep(Duration::from_secs(wait_s)).await;
                return transport.send(req).await;
            }
        }
    }
    Ok(resp)
}

#[derive(Clone)]
pub struct ReqwestHttpTransport {
    client: reqwest::Client,
}

impl ReqwestHttpTransport {
    pub fn new() -> AppResult<Self> {
        let client = reqwest::Client::builder()
            .user_agent("RepoDock/0.1.0")
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| AppError::Filesystem(format!("初始化 HTTP 客户端失败: {e}")))?;
        Ok(Self { client })
    }
}

impl Default for ReqwestHttpTransport {
    fn default() -> Self {
        Self::new().expect("Failed to construct Reqwest client")
    }
}

#[async_trait]
impl HttpTransport for ReqwestHttpTransport {
    async fn send(&self, req: HttpRequest) -> AppResult<HttpResponse> {
        let mut builder = match req.method {
            HttpMethod::Get => self.client.get(&req.url),
            HttpMethod::Post => self.client.post(&req.url),
            HttpMethod::Patch => self.client.patch(&req.url),
            HttpMethod::Put => self.client.put(&req.url),
            HttpMethod::Delete => self.client.delete(&req.url),
        };
        for (k, v) in req.headers {
            builder = builder.header(k, v);
        }
        if let Some(body) = req.json_body {
            builder = builder.json(&body);
        }
        let resp = builder
            .send()
            .await
            .map_err(|e| AppError::Filesystem(format!("网络请求失败: {e}")))?;
        let status = resp.status().as_u16();
        let mut headers = HashMap::new();
        for (k, v) in resp.headers() {
            if let Ok(val) = v.to_str() {
                headers.insert(k.as_str().to_ascii_lowercase(), val.to_string());
            }
        }
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Filesystem(format!("读取响应体失败: {e}")))?;
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

/// Deterministic offline mock transport for unit and integration tests.
#[derive(Clone, Default)]
pub struct MockHttpTransport {
    queue: Arc<Mutex<VecDeque<HttpResponse>>>,
    pub recorded: Arc<Mutex<Vec<HttpRequest>>>,
}

impl MockHttpTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_response(&self, resp: HttpResponse) {
        self.queue.lock().unwrap().push_back(resp);
    }

    pub fn push_json(&self, status: u16, body: Value) {
        self.push_response(HttpResponse {
            status,
            headers: HashMap::new(),
            body: body.to_string(),
        });
    }

    pub fn push_json_with_headers(&self, status: u16, headers: Vec<(&str, &str)>, body: Value) {
        let map = headers
            .into_iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
            .collect();
        self.push_response(HttpResponse {
            status,
            headers: map,
            body: body.to_string(),
        });
    }

    pub fn take_recorded(&self) -> Vec<HttpRequest> {
        std::mem::take(&mut *self.recorded.lock().unwrap())
    }
}

#[async_trait]
impl HttpTransport for MockHttpTransport {
    async fn send(&self, req: HttpRequest) -> AppResult<HttpResponse> {
        self.recorded.lock().unwrap().push(req.clone());
        let next = self.queue.lock().unwrap().pop_front();
        next.ok_or_else(|| {
            AppError::Filesystem(format!("MockHttpTransport queue empty for URL: {}", req.url))
        })
    }
}
