use repodock_core::models::{FileChangeKind, WorkingFileChange};

#[derive(Debug, Default)]
pub struct ParsedPorcelainStatus {
    pub head_oid: Option<String>,
    pub head_branch: Option<String>,
    pub is_detached: bool,
    pub upstream_ref: Option<String>,
    pub ahead_count: i64,
    pub behind_count: i64,
    pub staged_count: i64,
    pub unstaged_count: i64,
    pub untracked_count: i64,
    pub conflicted_count: i64,
    pub changes: Vec<WorkingFileChange>,
}

fn map_status_char(ch: char) -> FileChangeKind {
    match ch {
        'A' => FileChangeKind::Added,
        'D' => FileChangeKind::Deleted,
        'R' => FileChangeKind::Renamed,
        'C' => FileChangeKind::Copied,
        'T' => FileChangeKind::TypeChange,
        '?' => FileChangeKind::Untracked,
        'U' => FileChangeKind::Conflicted,
        _ => FileChangeKind::Modified,
    }
}

/// Parses `git status --porcelain=2 -z --branch` output safely, supporting Unicode,
/// spaces, and renames without quoting issues.
pub fn parse_porcelain_v2_z(raw: &[u8]) -> ParsedPorcelainStatus {
    let mut out = ParsedPorcelainStatus::default();
    let mut records = raw.split(|b| *b == 0);

    while let Some(rec_bytes) = records.next() {
        if rec_bytes.is_empty() {
            continue;
        }
        let rec = String::from_utf8_lossy(rec_bytes);

        if let Some(rest) = rec.strip_prefix("# branch.oid ") {
            if rest != "(initial)" {
                out.head_oid = Some(rest.to_string());
            }
        } else if let Some(rest) = rec.strip_prefix("# branch.head ") {
            if rest == "(detached)" {
                out.is_detached = true;
                out.head_branch = None;
            } else {
                out.is_detached = false;
                out.head_branch = Some(rest.to_string());
            }
        } else if let Some(rest) = rec.strip_prefix("# branch.upstream ") {
            out.upstream_ref = Some(rest.to_string());
        } else if let Some(rest) = rec.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(ahead) = part.strip_prefix('+') {
                    out.ahead_count = ahead.parse::<i64>().unwrap_or(0);
                } else if let Some(behind) = part.strip_prefix('-') {
                    out.behind_count = behind.parse::<i64>().unwrap_or(0);
                }
            }
        } else if let Some(rest) = rec.strip_prefix("1 ") {
            // Ordinary changed entry: 1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>
            let parts: Vec<&str> = rest.splitn(8, ' ').collect();
            if parts.len() == 8 {
                let mut xy = parts[0].chars();
                let x = xy.next().unwrap_or('.');
                let y = xy.next().unwrap_or('.');
                let path = parts[7].to_string();
                let staged = x != '.';
                let unstaged = y != '.';
                if staged {
                    out.staged_count += 1;
                }
                if unstaged {
                    out.unstaged_count += 1;
                }
                let kind = if staged {
                    map_status_char(x)
                } else {
                    map_status_char(y)
                };
                out.changes.push(WorkingFileChange {
                    path,
                    orig_path: None,
                    staged,
                    unstaged,
                    kind,
                    index_status: x,
                    worktree_status: y,
                });
            }
        } else if let Some(rest) = rec.strip_prefix("2 ") {
            // Renamed/copied entry: 2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <X><score> <path>\0<origPath>
            let parts: Vec<&str> = rest.splitn(9, ' ').collect();
            let orig_path = records
                .next()
                .map(|b| String::from_utf8_lossy(b).to_string());
            if parts.len() == 9 {
                let mut xy = parts[0].chars();
                let x = xy.next().unwrap_or('.');
                let y = xy.next().unwrap_or('.');
                let path = parts[8].to_string();
                let staged = x != '.';
                let unstaged = y != '.';
                if staged {
                    out.staged_count += 1;
                }
                if unstaged {
                    out.unstaged_count += 1;
                }
                out.changes.push(WorkingFileChange {
                    path,
                    orig_path,
                    staged,
                    unstaged,
                    kind: map_status_char(if staged { x } else { y }),
                    index_status: x,
                    worktree_status: y,
                });
            }
        } else if let Some(rest) = rec.strip_prefix("u ") {
            // Unmerged entry: u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
            let parts: Vec<&str> = rest.splitn(10, ' ').collect();
            if parts.len() == 10 {
                out.conflicted_count += 1;
                out.changes.push(WorkingFileChange {
                    path: parts[9].to_string(),
                    orig_path: None,
                    staged: false,
                    unstaged: true,
                    kind: FileChangeKind::Conflicted,
                    index_status: 'U',
                    worktree_status: 'U',
                });
            }
        } else if let Some(path) = rec.strip_prefix("? ") {
            out.untracked_count += 1;
            out.changes.push(WorkingFileChange {
                path: path.to_string(),
                orig_path: None,
                staged: false,
                unstaged: true,
                kind: FileChangeKind::Untracked,
                index_status: '?',
                worktree_status: '?',
            });
        }
    }

    out
}
