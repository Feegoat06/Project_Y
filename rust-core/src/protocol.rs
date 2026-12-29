use anyhow::Result;
use serde::Serialize;
use std::io::{self, Write};

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    Start {
        command: String,
        model: String,
        base_url: String,
    },
    Token {
        text: String,
    },
    Result {
        file: String,
        proposed: String,
        diff: String,
        added: usize,
        removed: usize,
        has_changes: bool,
    },
    Error {
        message: String,
    },
    Done,
}

pub fn emit_json(event: &StreamEvent) -> Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, event)?;
    stdout.write_all(b"\n")?;
    stdout.flush()?;
    Ok(())
}

pub fn emit_text(text: &str) -> Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_tagged_events() {
        let start = StreamEvent::Start {
            command: "edit".into(),
            model: "qwen2.5-coder:7b".into(),
            base_url: "http://127.0.0.1:11434/v1".into(),
        };
        let json = serde_json::to_string(&start).unwrap();
        assert!(json.contains("\"type\":\"start\""));
        assert!(json.contains("\"command\":\"edit\""));

        let token = StreamEvent::Token {
            text: "hello".into(),
        };
        let json = serde_json::to_string(&token).unwrap();
        assert_eq!(json, r#"{"type":"token","text":"hello"}"#);

        let done = StreamEvent::Done;
        assert_eq!(serde_json::to_string(&done).unwrap(), r#"{"type":"done"}"#);
    }
}
