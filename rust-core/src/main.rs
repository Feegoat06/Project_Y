mod cli;
mod client;
mod context;
mod diff;
mod extract;
mod protocol;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Command};
use client::{ChatMessage, OpenAiClient};
use context::{collect_context, read_target_file};
use diff::compute_unified_diff;
use extract::extract_code_block;
use protocol::{emit_json, emit_text, StreamEvent};
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let json_mode = cli.json;

    if let Err(err) = run(cli).await {
        let message = format!("{err:#}");
        if json_mode {
            let _ = emit_json(&StreamEvent::Error {
                message: message.clone(),
            });
        }
        eprintln!("Error: {message}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

async fn run(cli: Cli) -> Result<()> {
    let client = OpenAiClient::new(cli.base_url.clone(), cli.model.clone(), cli.api_key.clone())?;

    match cli.command {
        Command::Ask { prompt, context } => {
            if cli.json {
                emit_json(&StreamEvent::Start {
                    command: "ask".into(),
                    model: cli.model.clone(),
                    base_url: cli.base_url.clone(),
                })?;
            }

            let extra_context = collect_context(&context, cli.max_context_chars)?;
            let user_content = if extra_context.is_empty() {
                prompt
            } else {
                format!("Context:\n{extra_context}\nQuestion:\n{prompt}")
            };

            let messages = vec![
                ChatMessage::system(
                    "You are a concise, accurate local coding assistant. Answer clearly and directly.",
                ),
                ChatMessage::user(user_content),
            ];

            client
                .stream_chat(&messages, |token| {
                    if cli.json {
                        emit_json(&StreamEvent::Token {
                            text: token.to_string(),
                        })
                    } else {
                        emit_text(token)
                    }
                })
                .await?;

            if cli.json {
                emit_json(&StreamEvent::Done)?;
            } else {
                emit_text("\n")?;
            }
        }

        Command::Edit {
            file,
            prompt,
            context,
        } => {
            let file_display = file.display().to_string();
            let original = read_target_file(&file)?;
            let extra_context = collect_context(&context, cli.max_context_chars)?;

            if cli.json {
                emit_json(&StreamEvent::Start {
                    command: "edit".into(),
                    model: cli.model.clone(),
                    base_url: cli.base_url.clone(),
                })?;
            }

            let mut user_content = String::new();
            if !extra_context.is_empty() {
                user_content.push_str(&format!("Additional context:\n{extra_context}\n"));
            }
            user_content.push_str(&format!(
                "Target file: {file_display}\n```\n{original}\n```\n\nInstruction:\n{prompt}\n\nReturn ONLY the complete updated file inside a single fenced code block."
            ));

            let messages = vec![
                ChatMessage::system(
                    "You are a precise code editing assistant. Output ONLY the complete updated file inside a single markdown fenced code block, with no extra explanation.",
                ),
                ChatMessage::user(user_content),
            ];

            let raw_response = client
                .stream_chat(&messages, |token| {
                    if cli.json {
                        emit_json(&StreamEvent::Token {
                            text: token.to_string(),
                        })
                    } else {
                        Ok(())
                    }
                })
                .await?;

            let proposed = extract_code_block(&raw_response);
            let diff_summary = compute_unified_diff(&file_display, &original, &proposed);

            if cli.json {
                emit_json(&StreamEvent::Result {
                    file: file_display,
                    proposed,
                    diff: diff_summary.unified,
                    added: diff_summary.added,
                    removed: diff_summary.removed,
                    has_changes: diff_summary.has_changes,
                })?;
                emit_json(&StreamEvent::Done)?;
            } else if diff_summary.has_changes {
                emit_text(&diff_summary.unified)?;
            } else {
                emit_text("No changes proposed.\n")?;
            }
        }
    }

    Ok(())
}
