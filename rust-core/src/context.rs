use anyhow::{Context, Result};
use ignore::WalkBuilder;
use std::fs;
use std::path::Path;

pub fn read_target_file(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("Failed to read target file: {}", path.display()))
}

/// Collect context from files or directories while respecting `.gitignore`.
/// Output is truncated gracefully when reaching `max_chars`.
pub fn collect_context(paths: &[impl AsRef<Path>], max_chars: usize) -> Result<String> {
    if paths.is_empty() || max_chars == 0 {
        return Ok(String::new());
    }

    let mut buffer = String::new();
    let mut remaining = max_chars;

    for raw_path in paths {
        let path = raw_path.as_ref();
        if !path.exists() {
            anyhow::bail!("Context path does not exist: {}", path.display());
        }

        if path.is_file() {
            append_file_context(path, &mut buffer, &mut remaining);
        } else if path.is_dir() {
            let walker = WalkBuilder::new(path)
                .hidden(true)
                .git_ignore(true)
                .git_exclude(true)
                .build();

            for entry in walker.flatten() {
                if remaining == 0 {
                    break;
                }
                let entry_path = entry.path();
                if entry_path.is_file() {
                    append_file_context(entry_path, &mut buffer, &mut remaining);
                }
            }
        }

        if remaining == 0 {
            break;
        }
    }

    Ok(buffer)
}

fn append_file_context(path: &Path, buffer: &mut String, remaining: &mut usize) {
    if *remaining == 0 {
        return;
    }

    let Ok(content) = fs::read_to_string(path) else {
        // Skip binary or unreadable files quietly during directory walk
        return;
    };

    let header = format!("### File: {}\n```\n", path.display());
    let footer = "\n```\n\n";
    let overhead = header.chars().count() + footer.chars().count();

    if *remaining <= overhead {
        *remaining = 0;
        return;
    }

    let body_budget = *remaining - overhead;
    let body: String = content.chars().take(body_budget).collect();
    let used = overhead + body.chars().count();

    buffer.push_str(&header);
    buffer.push_str(&body);
    if body.len() < content.len() {
        buffer.push_str("\n... [truncated]");
    }
    buffer.push_str(footer);

    *remaining = remaining.saturating_sub(used);
}
