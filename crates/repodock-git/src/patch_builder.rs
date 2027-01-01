use std::collections::{HashMap, HashSet};

use repodock_core::error::GitError;
use repodock_core::models::{DiffLineKind, HunkLineSelection, ParsedDiff, PatchDirection};

/// Synthesizes a valid unified diff patch containing only the selected lines/hunks
/// for safe application via `git apply --cached --unidiff-zero --whitespace=nowarn -`
/// (with `--reverse` for `Unstage` and `Discard`).
pub fn build_partial_unified_patch(
    diff: &ParsedDiff,
    is_untracked: bool,
    direction: &PatchDirection,
    selections: &[HunkLineSelection],
) -> Result<String, GitError> {
    if diff.file_path.contains('\n') || diff.file_path.contains('\0') {
        return Err(GitError::UnsafeArgument("文件路径包含非法控制字符".into()));
    }
    if selections.is_empty() {
        return Err(GitError::CommandFailed("未选择任何变更行".into()));
    }

    let mut sel_map: HashMap<usize, HashSet<usize>> = HashMap::new();
    for s in selections {
        let entry = sel_map.entry(s.hunk_index).or_default();
        for idx in &s.line_indices {
            entry.insert(*idx);
        }
    }

    let treat_as_new_stage =
        matches!(direction, PatchDirection::Stage) && (diff.is_new_file || is_untracked);
    let reverse_mode = matches!(direction, PatchDirection::Unstage | PatchDirection::Discard);

    let mut hunk_blocks = Vec::new();
    let mut selected_change_count = 0usize;
    let mut line_offset_delta: i64 = 0;

    let mut total_added_in_file = 0usize;
    let mut selected_added_in_file = 0usize;
    for h in &diff.hunks {
        for l in &h.lines {
            if l.kind == DiffLineKind::Added {
                total_added_in_file += 1;
            }
        }
    }

    for (hunk_idx, hunk) in diff.hunks.iter().enumerate() {
        let Some(selected_lines) = sel_map.get(&hunk_idx) else {
            continue;
        };

        let mut body = Vec::<(char, String, bool)>::new();
        let mut old_count: u32 = 0;
        let mut new_count: u32 = 0;
        let mut hunk_has_selected = false;

        for (li, line) in hunk.lines.iter().enumerate() {
            let is_sel = selected_lines.contains(&li);
            match line.kind {
                DiffLineKind::Context => {
                    body.push((' ', line.content.clone(), line.no_newline_at_eof));
                    old_count += 1;
                    new_count += 1;
                }
                DiffLineKind::Added => {
                    if !reverse_mode {
                        if is_sel {
                            body.push(('+', line.content.clone(), line.no_newline_at_eof));
                            new_count += 1;
                            hunk_has_selected = true;
                            selected_change_count += 1;
                        }
                        // Unselected added line omitted when staging
                    } else if is_sel {
                        body.push(('+', line.content.clone(), line.no_newline_at_eof));
                        new_count += 1;
                        hunk_has_selected = true;
                        selected_change_count += 1;
                        selected_added_in_file += 1;
                    } else {
                        // Unselected added line becomes context when reversing
                        body.push((' ', line.content.clone(), line.no_newline_at_eof));
                        old_count += 1;
                        new_count += 1;
                    }
                }
                DiffLineKind::Deleted => {
                    if !reverse_mode {
                        if is_sel {
                            body.push(('-', line.content.clone(), line.no_newline_at_eof));
                            old_count += 1;
                            hunk_has_selected = true;
                            selected_change_count += 1;
                        } else {
                            // Unselected deleted line stays as context when staging
                            body.push((' ', line.content.clone(), line.no_newline_at_eof));
                            old_count += 1;
                            new_count += 1;
                        }
                    } else if is_sel {
                        body.push(('-', line.content.clone(), line.no_newline_at_eof));
                        old_count += 1;
                        hunk_has_selected = true;
                        selected_change_count += 1;
                    }
                    // Unselected deleted line omitted when reversing
                }
                DiffLineKind::Meta => {}
            }
        }

        if !hunk_has_selected {
            continue;
        }

        let old_start = if treat_as_new_stage {
            0
        } else {
            hunk.old_start
        };
        let new_start = if treat_as_new_stage {
            1
        } else if reverse_mode {
            hunk.new_start
        } else {
            let computed = (hunk.old_start as i64) + line_offset_delta;
            computed.max(1) as u32
        };

        let mut block = format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@\n");
        for (prefix, content, no_nl) in body {
            block.push(prefix);
            block.push_str(&content);
            block.push('\n');
            if no_nl {
                block.push_str("\\ No newline at end of file\n");
            }
        }
        line_offset_delta += (new_count as i64) - (old_count as i64);
        hunk_blocks.push(block);
    }

    if selected_change_count == 0 || hunk_blocks.is_empty() {
        return Err(GitError::CommandFailed("所选范围不包含有效变更行".into()));
    }

    let full_new_unstage = reverse_mode
        && diff.is_new_file
        && total_added_in_file > 0
        && selected_added_in_file == total_added_in_file;

    let path = &diff.file_path;
    let mut patch = format!("diff --git a/{path} b/{path}\n");
    if treat_as_new_stage || full_new_unstage {
        patch.push_str("new file mode 100644\n");
        patch.push_str("--- /dev/null\n");
        patch.push_str(&format!("+++ b/{path}\n"));
    } else if diff.is_deleted_file {
        patch.push_str("deleted file mode 100644\n");
        patch.push_str(&format!("--- a/{path}\n"));
        patch.push_str("+++ /dev/null\n");
    } else {
        patch.push_str(&format!("--- a/{path}\n"));
        patch.push_str(&format!("+++ b/{path}\n"));
    }

    for block in hunk_blocks {
        patch.push_str(&block);
    }
    if !patch.ends_with('\n') {
        patch.push('\n');
    }
    Ok(patch)
}
