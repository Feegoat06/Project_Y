use anyhow::{Context, Result};
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: content.into(),
        }
    }
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
    temperature: f32,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionChunk {
    #[serde(default)]
    choices: Vec<ChunkChoice>,
}

#[derive(Debug, Deserialize)]
struct ChunkChoice {
    #[serde(default)]
    delta: ChunkDelta,
}

#[derive(Debug, Default, Deserialize)]
struct ChunkDelta {
    #[serde(default)]
    content: Option<String>,
}

pub struct OpenAiClient {
    http: Client,
    base_url: String,
    model: String,
    api_key: Option<String>,
}

impl OpenAiClient {
    pub fn new(base_url: String, model: String, api_key: Option<String>) -> Result<Self> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .context("Failed to initialize HTTP client")?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            model,
            api_key,
        })
    }

    pub async fn stream_chat<F>(&self, messages: &[ChatMessage], mut on_token: F) -> Result<String>
    where
        F: FnMut(&str) -> Result<()>,
    {
        let endpoint = format!("{}/chat/completions", self.base_url);
        let payload = ChatCompletionRequest {
            model: &self.model,
            messages,
            stream: true,
            temperature: 0.2,
        };

        let mut req = self.http.post(&endpoint).json(&payload);
        if let Some(key) = &self.api_key {
            if !key.trim().is_empty() {
                req = req.bearer_auth(key.trim());
            }
        }

        let resp = req.send().await.with_context(|| {
            format!(
                "Failed to connect to local model endpoint at {endpoint}. Make sure Ollama / llama.cpp / LM Studio is running."
            )
        })?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("Local model server returned HTTP {status}: {body}");
        }

        let mut stream = resp.bytes_stream();
        let mut line_buffer = String::new();
        let mut full_content = String::new();

        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result.context("Error while reading SSE stream from local model")?;
            let text = String::from_utf8_lossy(&chunk);
            line_buffer.push_str(&text);

            while let Some(newline_pos) = line_buffer.find('\n') {
                let raw_line = line_buffer[..newline_pos].trim_end_matches('\r').to_string();
                line_buffer.drain(..=newline_pos);

                if let Some(token) = parse_sse_line(&raw_line)? {
                    if !token.is_empty() {
                        on_token(&token)?;
                        full_content.push_str(&token);
                    }
                }
            }
        }

        // Flush any trailing line without a newline
        let trailing = line_buffer.trim();
        if !trailing.is_empty() {
            if let Some(token) = parse_sse_line(trailing)? {
                if !token.is_empty() {
                    on_token(&token)?;
                    full_content.push_str(&token);
                }
            }
        }

        Ok(full_content)
    }
}

fn parse_sse_line(line: &str) -> Result<Option<String>> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with(':') {
        return Ok(None);
    }

    let Some(data) = trimmed.strip_prefix("data:") else {
        return Ok(None);
    };
    let data = data.trim();

    if data == "[DONE]" {
        return Ok(None);
    }

    let parsed: ChatCompletionChunk = match serde_json::from_str(data) {
        Ok(chunk) => chunk,
        Err(_) => return Ok(None),
    };

    let content = parsed
        .choices
        .into_iter()
        .next()
        .and_then(|c| c.delta.content);

    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_sse_chunk() {
        let line = r#"data: {"choices":[{"delta":{"content":"fn main()"}}]}"#;
        assert_eq!(parse_sse_line(line).unwrap(), Some("fn main()".into()));
    }

    #[test]
    fn ignores_done_and_comments() {
        assert_eq!(parse_sse_line("data: [DONE]").unwrap(), None);
        assert_eq!(parse_sse_line(": keep-alive").unwrap(), None);
        assert_eq!(parse_sse_line("").unwrap(), None);
        assert_eq!(parse_sse_line("data: {malformed").unwrap(), None);
    }
}
