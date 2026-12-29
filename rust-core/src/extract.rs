/// Extract code from a local LLM response.
///
/// Strategy for small local models (e.g. 7B):
/// - Look for Markdown fenced code blocks (```lang ... ```).
/// - If multiple blocks exist, return the longest block (most likely the full updated file).
/// - If no fenced block exists, fall back to the trimmed raw response.
pub fn extract_code_block(response: &str) -> String {
    let mut blocks: Vec<String> = Vec::new();
    let mut in_block = false;
    let mut current = Vec::new();

    for line in response.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if in_block {
                blocks.push(current.join("\n"));
                current.clear();
                in_block = false;
            } else {
                in_block = true;
            }
            continue;
        }

        if in_block {
            current.push(line);
        }
    }

    // Handle unclosed fence gracefully (e.g. model hit max tokens)
    if in_block && !current.is_empty() {
        blocks.push(current.join("\n"));
    }

    let extracted = blocks
        .into_iter()
        .max_by_key(|b| b.len())
        .unwrap_or_else(|| response.trim().to_string());

    if extracted.is_empty() || extracted.ends_with('\n') {
        extracted
    } else {
        format!("{extracted}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_single_fenced_block() {
        let raw = "Sure, here is the update:\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\nHope this helps!";
        let expected = "fn main() {\n    println!(\"hi\");\n}\n";
        assert_eq!(extract_code_block(raw), expected);
    }

    #[test]
    fn picks_longest_block_when_multiple_exist() {
        let raw = "```rust\nlet x = 1;\n```\nFull file:\n```rust\nfn main() {\n    let x = 1;\n    println!(\"{x}\");\n}\n```";
        let expected = "fn main() {\n    let x = 1;\n    println!(\"{x}\");\n}\n";
        assert_eq!(extract_code_block(raw), expected);
    }

    #[test]
    fn handles_unclosed_fence_and_plain_fallback() {
        let unclosed = "```python\ndef f():\n    return 42";
        assert_eq!(extract_code_block(unclosed), "def f():\n    return 42\n");

        let plain = "  const x = 1;  ";
        assert_eq!(extract_code_block(plain), "const x = 1;\n");
    }
}
