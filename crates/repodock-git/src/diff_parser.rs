use repodock_core::models::{DiffHunk, DiffLine, DiffLineKind, ParsedDiff};

const MAX_DIFF_BYTES: usize = 1_500_000;
const MAX_DIFF_LINES: usize = 8_000;

fn parse_hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    let inner = line.strip_prefix("@@ ")?;
    let (ranges, _) = inner.split_once(" @@")?;
    let mut parts = ranges.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;

    let parse_pair = |s: &str| -> Option<(u32, u32)> {
        if let Some((a, b)) = s.split_once(',') {
            Some((a.parse().ok()?, b.parse().ok()?))
        } else {
            Some((s.parse().ok()?, 1))
        }
    };

    let (old_start, old_lines) = parse_pair(old_part)?;
    let (new_start, new_lines) = parse_pair(new_part)?;
    Some((old_start, old_lines, new_start, new_lines))
}

pub fn parse_unified_diff(file_path: &str, staged: bool, raw_bytes: &[u8]) -> ParsedDiff {
    if raw_bytes.is_empty() {
        return ParsedDiff {
            file_path: file_path.to_string(),
            staged,
            is_binary: false,
            is_new_file: false,
            is_deleted_file: false,
            truncated: false,
            total_lines: 0,
            additions: 0,
            deletions: 0,
            hunks: Vec::new(),
            raw_notice: Some("无文本差异".to_string()),
        };
    }

    let truncated_by_bytes = raw_bytes.len() > MAX_DIFF_BYTES;
    let slice = if truncated_by_bytes {
        &raw_bytes[..MAX_DIFF_BYTES]
    } else {
        raw_bytes
    };
    let text = String::from_utf8_lossy(slice);

    if (text.contains("Binary files ") && text.contains(" differ"))
        || text.contains("GIT binary patch")
    {
        return ParsedDiff {
            file_path: file_path.to_string(),
            staged,
            is_binary: true,
            is_new_file: false,
            is_deleted_file: false,
            truncated: false,
            total_lines: 0,
            additions: 0,
            deletions: 0,
            hunks: Vec::new(),
            raw_notice: Some("二进制文件，暂不内联渲染文本差异".to_string()),
        };
    }

    let mut is_new_file = false;
    let mut is_deleted_file = false;
    let mut hunks = Vec::new();
    let mut current_hunk: Option<DiffHunk> = None;
    let mut old_cur = 0u32;
    let mut new_cur = 0u32;
    let mut additions = 0usize;
    let mut deletions = 0usize;
    let mut total_lines = 0usize;
    let mut truncated = truncated_by_bytes;

    for line in text.lines() {
        if current_hunk.is_none() {
            if line.starts_with("new file mode") || line == "--- /dev/null" {
                is_new_file = true;
            } else if line.starts_with("deleted file mode") || line == "+++ /dev/null" {
                is_deleted_file = true;
            }
        }
        if total_lines >= MAX_DIFF_LINES {
            truncated = true;
            break;
        }
        if line.starts_with("@@ ") {
            if let Some(h) = current_hunk.take() {
                hunks.push(h);
            }
            if let Some((os, ol, ns, nl)) = parse_hunk_header(line) {
                old_cur = os;
                new_cur = ns;
                current_hunk = Some(DiffHunk {
                    header: line.to_string(),
                    old_start: os,
                    old_lines: ol,
                    new_start: ns,
                    new_lines: nl,
                    lines: Vec::new(),
                });
            }
            continue;
        }

        if let Some(hunk) = current_hunk.as_mut() {
            if line.starts_with("\\ No newline at end of file") {
                if let Some(last) = hunk.lines.last_mut() {
                    last.no_newline_at_eof = true;
                }
                continue;
            }
            total_lines += 1;
            if let Some(rest) = line.strip_prefix('+') {
                additions += 1;
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Added,
                    old_line: None,
                    new_line: Some(new_cur),
                    content: rest.to_string(),
                    no_newline_at_eof: false,
                });
                new_cur += 1;
            } else if let Some(rest) = line.strip_prefix('-') {
                deletions += 1;
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Deleted,
                    old_line: Some(old_cur),
                    new_line: None,
                    content: rest.to_string(),
                    no_newline_at_eof: false,
                });
                old_cur += 1;
            } else if let Some(rest) = line.strip_prefix(' ') {
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Context,
                    old_line: Some(old_cur),
                    new_line: Some(new_cur),
                    content: rest.to_string(),
                    no_newline_at_eof: false,
                });
                old_cur += 1;
                new_cur += 1;
            } else {
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Meta,
                    old_line: None,
                    new_line: None,
                    content: line.to_string(),
                    no_newline_at_eof: false,
                });
            }
        }
    }

    if let Some(h) = current_hunk.take() {
        hunks.push(h);
    }

    let raw_notice = if truncated {
        Some(format!("差异过大，已按阈值截断显示前 {total_lines} 行"))
    } else {
        None
    };

    ParsedDiff {
        file_path: file_path.to_string(),
        staged,
        is_binary: false,
        is_new_file,
        is_deleted_file,
        truncated,
        total_lines,
        additions,
        deletions,
        hunks,
        raw_notice,
    }
}
