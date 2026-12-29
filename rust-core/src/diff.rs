use similar::{ChangeTag, TextDiff};

#[derive(Debug, Clone)]
pub struct DiffSummary {
    pub unified: String,
    pub added: usize,
    pub removed: usize,
    pub has_changes: bool,
}

pub fn compute_unified_diff(file_label: &str, original: &str, proposed: &str) -> DiffSummary {
    let diff = TextDiff::from_lines(original, proposed);

    let mut added = 0usize;
    let mut removed = 0usize;
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => removed += 1,
            ChangeTag::Equal => {}
        }
    }

    let unified = diff
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{file_label}"), &format!("b/{file_label}"))
        .to_string();

    DiffSummary {
        has_changes: added > 0 || removed > 0,
        unified,
        added,
        removed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_added_and_removed_lines() {
        let orig = "fn main() {\n    println!(\"old\");\n}\n";
        let next = "fn main() {\n    println!(\"new\");\n    println!(\"extra\");\n}\n";
        let summary = compute_unified_diff("main.rs", orig, next);

        assert!(summary.has_changes);
        assert_eq!(summary.removed, 1);
        assert_eq!(summary.added, 2);
        assert!(summary.unified.contains("--- a/main.rs"));
        assert!(summary.unified.contains("+++ b/main.rs"));
        assert!(summary.unified.contains("-    println!(\"old\");"));
        assert!(summary.unified.contains("+    println!(\"new\");"));
    }

    #[test]
    fn detects_no_changes() {
        let text = "let x = 1;\n";
        let summary = compute_unified_diff("a.rs", text, text);
        assert!(!summary.has_changes);
        assert_eq!(summary.added, 0);
        assert_eq!(summary.removed, 0);
    }
}
