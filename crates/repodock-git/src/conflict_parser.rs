use std::collections::HashMap;

use repodock_core::error::GitError;
use repodock_core::models::{
    ConflictChoice, ConflictHunk, ConflictHunkDecision, ConflictedFileDetail,
};

fn is_binary_bytes(bytes: &[u8]) -> bool {
    let check_len = bytes.len().min(8192);
    bytes[..check_len].contains(&0)
}

fn detect_line_ending(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

pub fn parse_conflict_markers(file_path: &str, bytes: &[u8]) -> ConflictedFileDetail {
    if is_binary_bytes(bytes) {
        return ConflictedFileDetail {
            file_path: file_path.to_string(),
            is_binary: true,
            is_deleted_side: false,
            raw_notice: Some("二进制文件存在冲突，请使用「接受己方 (Ours)」或「接受对方 (Theirs)」整文件解决。".into()),
            hunks: Vec::new(),
        };
    }

    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().collect();
    let mut hunks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        if let Some(rest) = lines[i].strip_prefix("<<<<<<<") {
            let start_line = i + 1;
            let ours_label = rest.trim().to_string();
            let mut ours_lines = Vec::new();
            let mut base_lines: Option<Vec<String>> = None;
            let mut theirs_lines = Vec::new();
            let mut theirs_label = String::new();

            #[derive(PartialEq)]
            enum Section {
                Ours,
                Base,
                Theirs,
            }
            let mut section = Section::Ours;
            let mut j = i + 1;
            let mut closed = false;

            while j < lines.len() {
                let line = lines[j];
                if section == Section::Ours && line.starts_with("|||||||") {
                    section = Section::Base;
                    base_lines = Some(Vec::new());
                } else if (section == Section::Ours || section == Section::Base)
                    && line == "======="
                {
                    section = Section::Theirs;
                } else if let Some(t_rest) = line.strip_prefix(">>>>>>>") {
                    if section == Section::Theirs {
                        theirs_label = t_rest.trim().to_string();
                        closed = true;
                        break;
                    }
                } else {
                    match section {
                        Section::Ours => ours_lines.push(line.to_string()),
                        Section::Base => {
                            if let Some(ref mut b) = base_lines {
                                b.push(line.to_string());
                            }
                        }
                        Section::Theirs => theirs_lines.push(line.to_string()),
                    }
                }
                j += 1;
            }

            if closed {
                hunks.push(ConflictHunk {
                    index: hunks.len(),
                    ours_label: if ours_label.is_empty() {
                        "HEAD (Ours)".into()
                    } else {
                        ours_label
                    },
                    theirs_label: if theirs_label.is_empty() {
                        "Incoming (Theirs)".into()
                    } else {
                        theirs_label
                    },
                    start_line,
                    end_line: j + 1,
                    ours_lines,
                    base_lines,
                    theirs_lines,
                });
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }

    let raw_notice = if hunks.is_empty() {
        Some("未检测到文本冲突标记，可能是删改冲突 (modify/delete) 或已手动编辑完成，可选择接受己方/对方或标记为已解决。".into())
    } else {
        None
    };

    ConflictedFileDetail {
        file_path: file_path.to_string(),
        is_binary: false,
        is_deleted_side: hunks.is_empty(),
        raw_notice,
        hunks,
    }
}

pub fn apply_hunk_decisions(
    bytes: &[u8],
    decisions: &[ConflictHunkDecision],
) -> Result<Vec<u8>, GitError> {
    if is_binary_bytes(bytes) {
        return Err(GitError::CommandFailed("二进制文件不支持按冲突块解决".into()));
    }

    let text = String::from_utf8_lossy(bytes);
    let eol = detect_line_ending(&text);
    let has_trailing_newline = text.ends_with('\n');
    let lines: Vec<&str> = text.lines().collect();

    let decision_map: HashMap<usize, &ConflictChoice> = decisions
        .iter()
        .map(|d| (d.hunk_index, &d.choice))
        .collect();

    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    let mut hunk_idx = 0usize;

    while i < lines.len() {
        if lines[i].starts_with("<<<<<<<") {
            let mut ours_lines = Vec::new();
            let mut theirs_lines = Vec::new();

            #[derive(PartialEq)]
            enum Section {
                Ours,
                Base,
                Theirs,
            }
            let mut section = Section::Ours;
            let mut j = i + 1;
            let mut closed = false;

            while j < lines.len() {
                let line = lines[j];
                if section == Section::Ours && line.starts_with("|||||||") {
                    section = Section::Base;
                } else if (section == Section::Ours || section == Section::Base)
                    && line == "======="
                {
                    section = Section::Theirs;
                } else if line.starts_with(">>>>>>>") && section == Section::Theirs {
                    closed = true;
                    break;
                } else {
                    match section {
                        Section::Ours => ours_lines.push(line.to_string()),
                        Section::Base => {}
                        Section::Theirs => theirs_lines.push(line.to_string()),
                    }
                }
                j += 1;
            }

            if closed {
                let choice = decision_map.get(&hunk_idx).ok_or_else(|| {
                    GitError::CommandFailed(format!("冲突块 #{} 尚未选择解决方式", hunk_idx + 1))
                })?;
                match choice {
                    ConflictChoice::Ours => out_lines.extend(ours_lines),
                    ConflictChoice::Theirs => out_lines.extend(theirs_lines),
                    ConflictChoice::BothOursFirst => {
                        out_lines.extend(ours_lines);
                        out_lines.extend(theirs_lines);
                    }
                    ConflictChoice::BothTheirsFirst => {
                        out_lines.extend(theirs_lines);
                        out_lines.extend(ours_lines);
                    }
                }
                hunk_idx += 1;
                i = j + 1;
                continue;
            }
        }
        out_lines.push(lines[i].to_string());
        i += 1;
    }

    let mut result = out_lines.join(eol);
    if has_trailing_newline && !out_lines.is_empty() {
        result.push_str(eol);
    }
    Ok(result.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_resolves_diff3_and_crlf() {
        let raw = "top\r\n<<<<<<< HEAD\r\nours\r\n||||||| base\r\norig\r\n=======\r\ntheirs\r\n>>>>>>> feature\r\nbottom\r\n";
        let detail = parse_conflict_markers("a.txt", raw.as_bytes());
        assert!(!detail.is_binary);
        assert_eq!(detail.hunks.len(), 1);
        assert_eq!(detail.hunks[0].ours_lines, vec!["ours"]);
        assert_eq!(detail.hunks[0].base_lines.as_ref().unwrap(), &vec!["orig".to_string()]);
        assert_eq!(detail.hunks[0].theirs_lines, vec!["theirs"]);

        // Missing decision must fail
        assert!(apply_hunk_decisions(raw.as_bytes(), &[]).is_err());

        let resolved = apply_hunk_decisions(
            raw.as_bytes(),
            &[ConflictHunkDecision {
                hunk_index: 0,
                choice: ConflictChoice::BothOursFirst,
            }],
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(resolved).unwrap(),
            "top\r\nours\r\ntheirs\r\nbottom\r\n"
        );
    }

    #[test]
    fn detects_binary_conflict_file() {
        let detail = parse_conflict_markers("img.png", &[0x89, 0x50, 0x4E, 0x47, 0x00, 0x01]);
        assert!(detail.is_binary);
        assert!(detail.hunks.is_empty());
    }
}
