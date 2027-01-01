# RepoDock

**RepoDock** 是一个集 **Git 版本控制、GitHub 远程仓库管理、本地仓库组织与多仓库批量操作** 于一体的跨平台现代化桌面客户端，基于 **Tauri v2 + Rust (7 Crates) + SQLite WAL/FTS5 + React 19 + TypeScript + Tailwind CSS v4** 构建。

## 核心特性

- **双工作模式**
  - **仓库工作台（Workbench）**：统一纳管本地仓库、GitHub 远程仓库及一对多本地副本；支持表格/卡片视图、虚拟滚动、右侧详情预览窗格、单选/多选（`Shift` / `Ctrl` / `Cmd` / 显式多选模式 / 全选）、自定义列表、智能规则列表与标签。
  - **仓库工作区（Studio）**：提供日常 Git 版本控制能力，包括变更与 Diff（单栏/双栏）、行级暂存/取消暂存、Commit/Amend/Undo/Revert、分支管理、历史对比、可视化冲突解决、Stash、Pull Requests、Remotes、Submodule、Git LFS 与残留锁清理。
- **批量任务调度引擎**：支持预检报告、风险分级、高危口令确认、并发限流、单仓故障隔离与失败项单独重试。
- **多账号与身份管理**：支持 PAT、导入 GitHub CLI (`gh`) 与 OAuth Device Flow 登录；访问令牌仅存操作系统钥匙串（OS Keychain）；支持全局 Git 身份与多场景作者画像批量写入。
- **跨平台窗口适配 & 简约设计**：macOS 采用原生 `Overlay` 红绿灯标题栏，Windows/Linux 采用无边框 Fluent 窗口控制栏；遵循统一 **Quiet Workbench** 设计系统（见 [DESIGN.md](./DESIGN.md)）。
- **软件内检查更新**：通过 GitHub Releases API 检测新版本、解析 SemVer、自动匹配当前系统/架构安装包（`.dmg` / `.msi` / `.AppImage`），支持启动静默检查、状态栏提醒与忽略指定版本。

## 架构概览

```text
repo-dock/
├── crates/
│   ├── repodock-core/     # 领域模型、错误类型、Trait 接口与过滤规则
│   ├── repodock-db/       # SQLite WAL + FTS5 持久化与批量查询引擎
│   ├── repodock-git/      # git2 + 无 Shell git CLI 混合引擎与冲突/Diff 解析
│   ├── repodock-fs/       # 目录扫描发现与安全回收站/移动操作
│   ├── repodock-github/   # GitHub GraphQL/REST 适配器与 OS Keychain 凭证封装
│   └── repodock-app/      # 统一应用服务（仓库/远程/账号/批量/监听/设置/更新）
├── src-tauri/             # Tauri v2 桌面壳与 IPC 命令注册
├── src/                   # React 19 + TypeScript + Tailwind CSS v4 前端
│   ├── components/ui/     # 统一基础组件库（Button/Field/Surface/Controls/Overlay）
│   ├── hooks/             # useListSelection 等通用交互 Hook
│   └── lib/bridge/        # Tauri IPC 与跨平台窗口控制桥接层
└── .github/workflows/     # CI 与跨平台 Release 自动构建工作流
```

## 本地开发与验证

### 前置依赖
- Node.js 20+ 与 `npm`
- Rust 1.85+ (`cargo`)
- Git（可选：Git LFS、`gh` CLI）

### 常用命令

```bash
# 安装前端依赖
npm install

# 前端开发预览
npm run dev

# 启动桌面客户端开发模式
npm run tauri

# 类型检查 + 前端打包
npm run build

# 前端单元测试
npm test -- --run

# Rust 全工作空间编译检查
cargo check --workspace

# Rust 核心 Crate 单元测试
cargo test -p repodock-core -p repodock-db -p repodock-git -p repodock-fs -p repodock-github -p repodock-app

# 构建桌面安装包
npm run tauri:build
```

## 安全设计

- 所有外部 Git / CLI 命令均以参数数组（zero-shell `argv`）调用，拦截参数注入与路径穿越。
- GitHub 访问令牌仅保存在操作系统钥匙串（Apple Keychain / Windows Credential Manager），不写入 SQLite 数据库。
- 严格区分 **移出列表 / 注销记录 / 移入废纸篓 / 永久删除本地文件 / 删除远程仓库** 四个层级，并强制预检与确认口令。
- 软件更新校验严格 `owner/repo` 格式，外部链接打开仅允许 `http://` 与 `https://`。

## License

[MIT](./LICENSE)
