//! AI providers behind one interface.

pub mod anthropic;
pub mod demo;
pub mod ollama;

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{CoreError, context::Image};

/// Where a request is processed. Shown next to every message and drives the interface accent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    /// Stays on this computer.
    Local,
    /// Goes to another machine the user configured.
    Network,
    /// Goes to a company's servers.
    Cloud,
}

impl Destination {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Network => "network",
            Self::Cloud => "cloud",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub label: String,
    pub vision: bool,
    pub tools: bool,
    pub thinking: bool,
    pub destination: Destination,
    /// Largest context window the model supports, in tokens.
    pub context: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    pub content: String,
    pub is_error: bool,
    pub image: Option<Arc<Image>>,
}

#[derive(Debug, Clone)]
pub enum ChatMessage {
    User {
        text: String,
        images: Vec<Arc<Image>>,
    },
    /// `raw` is the provider's own form of the message. Claude requires it to be sent back
    /// unchanged while a tool loop is running.
    Assistant {
        text: String,
        calls: Vec<ToolCall>,
        raw: Option<Value>,
    },
    ToolResults(Vec<ToolResult>),
}

impl ChatMessage {
    pub fn chars(&self) -> usize {
        match self {
            Self::User { text, .. } => text.chars().count(),
            Self::Assistant { text, calls, .. } => {
                text.chars().count() + calls.iter().map(|c| c.args.to_string().len()).sum::<usize>()
            }
            Self::ToolResults(r) => r.iter().map(|r| r.content.chars().count()).sum(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub model: String,
    pub system: String,
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolDef>,
    pub max_output_tokens: u32,
    pub context_tokens: u32,
    /// None when the model has no such option.
    pub think: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    End,
    ToolUse,
    MaxTokens,
    Refused,
}

#[derive(Debug, Clone)]
pub struct Turn {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub raw: Option<Value>,
    pub stop: Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    Thinking,
    Text(String),
}

pub type Sink<'a> = &'a mut (dyn FnMut(StreamEvent) + Send);

#[async_trait]
pub trait Provider: Send + Sync {
    async fn models(&self) -> Result<Vec<ModelInfo>, CoreError>;

    /// Runs one model turn. Dropping the future cancels the request. A turn that ends early is an
    /// error, never a silently shortened answer.
    async fn chat(&self, request: &ChatRequest, sink: Sink<'_>) -> Result<Turn, CoreError>;
}
