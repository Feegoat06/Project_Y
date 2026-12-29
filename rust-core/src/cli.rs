use clap::{Parser, Subcommand};
use std::path::PathBuf;

pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434/v1";
pub const DEFAULT_MODEL: &str = "qwen2.5-coder:7b";
pub const DEFAULT_MAX_CONTEXT_CHARS: usize = 24_000;

#[derive(Debug, Parser)]
#[command(
    name = "local-coder",
    version,
    about = "Lightweight offline local LLM coding assistant (Ollama / llama.cpp / LM Studio)"
)]
pub struct Cli {
    /// OpenAI-compatible API base URL (e.g. http://127.0.0.1:11434/v1)
    #[arg(long, global = true, default_value = DEFAULT_BASE_URL)]
    pub base_url: String,

    /// Model name served by the local backend
    #[arg(long, global = true, default_value = DEFAULT_MODEL)]
    pub model: String,

    /// Optional Bearer API key (leave empty for local Ollama / llama.cpp)
    #[arg(long, global = true)]
    pub api_key: Option<String>,

    /// Emit newline-delimited JSON (NDJSON) events to stdout
    #[arg(long, global = true)]
    pub json: bool,

    /// Maximum total characters loaded from --context paths
    #[arg(long, global = true, default_value_t = DEFAULT_MAX_CONTEXT_CHARS)]
    pub max_context_chars: usize,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Ask the local model a question (streaming response)
    Ask {
        /// Question or instruction for the model
        prompt: String,

        /// Optional context files or directories (respects .gitignore)
        #[arg(long = "context", short = 'c')]
        context: Vec<PathBuf>,
    },

    /// Edit a target file and preview a line-level unified diff (never overwrites without confirmation)
    Edit {
        /// Path to the file to edit
        file: PathBuf,

        /// Edit instruction describing the desired change
        #[arg(long, short = 'p')]
        prompt: String,

        /// Optional extra context files or directories (respects .gitignore)
        #[arg(long = "context", short = 'c')]
        context: Vec<PathBuf>,
    },
}
