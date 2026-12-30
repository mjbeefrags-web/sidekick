//! Ollama's native API (`/api/chat`, `/api/tags`).

use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use super::*;
use crate::settings::is_loopback;

/// Loading a large model from disk happens before the first byte.
const FIRST_BYTE: Duration = Duration::from_secs(240);
const IDLE: Duration = Duration::from_secs(90);
const MAX_LINE: usize = 4 * 1024 * 1024;

pub struct Ollama {
    base: String,
    http: Client,
    loopback: bool,
}

#[derive(Deserialize)]
struct Tags {
    #[serde(default)]
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    #[serde(default)]
    remote_host: Option<String>,
    #[serde(default)]
    remote_model: Option<String>,
    #[serde(default)]
    capabilities: Option<Vec<String>>,
    #[serde(default)]
    details: TagDetails,
}

#[derive(Deserialize, Default)]
struct TagDetails {
    #[serde(default)]
    context_length: Option<u32>,
    #[serde(default)]
    parameter_size: Option<String>,
}

#[derive(Deserialize)]
struct Chunk {
    #[serde(default)]
    message: Option<ChunkMessage>,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    done_reason: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Deserialize)]
struct ChunkMessage {
    #[serde(default)]
    content: String,
    #[serde(default)]
    thinking: Option<String>,
    #[serde(default)]
    tool_calls: Vec<ChunkCall>,
}

#[derive(Deserialize)]
struct ChunkCall {
    #[serde(default)]
    id: Option<String>,
    function: ChunkFunction,
}

#[derive(Deserialize)]
struct ChunkFunction {
    name: String,
    #[serde(default)]
    arguments: Value,
}

/// Reads a whole reply, but never more than `limit` bytes of it.
async fn read_json<T: serde::de::DeserializeOwned>(mut response: Response, limit: usize) -> Option<T> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > limit {
            return None;
        }
    }
    serde_json::from_slice(&bytes).ok()
}

impl Ollama {
    pub fn new(base: &str) -> Result<Self, CoreError> {
        let loopback = is_loopback(base);
        let mut builder = Client::builder()
            .connect_timeout(Duration::from_secs(4))
            // A redirect could move a "local" request to another host.
            .redirect(reqwest::redirect::Policy::none());
        if loopback {
            builder = builder.no_proxy();
        }
        let http = builder.build().map_err(|_| CoreError::system("The network client couldn't start."))?;
        Ok(Self { base: base.trim_end_matches('/').to_owned(), http, loopback })
    }

    fn unreachable(&self, e: &reqwest::Error) -> CoreError {
        tracing::warn!(connect = e.is_connect(), timeout = e.is_timeout(), "ollama request failed");
        if e.is_timeout() {
            CoreError::new("timeout", "Ollama didn't respond in time. It may be busy loading a model. Try again.")
        } else {
            CoreError::new(
                "provider_offline",
                format!("Sidekick can't reach Ollama at {}. Start Ollama, then try again.", self.base),
            )
        }
    }

    async fn failure(model: &str, response: Response) -> CoreError {
        let status = response.status();
        let detail = read_json::<Value>(response, 64 * 1024)
            .await
            .and_then(|v| v["error"].as_str().map(|s| crate::context::clip(s, 300).0))
            .unwrap_or_default();
        tracing::warn!(status = status.as_u16(), "ollama returned an error");
        match status {
            StatusCode::NOT_FOUND => CoreError::new(
                "model_missing",
                format!(
                    "Ollama doesn't have the model \"{model}\". Choose another in Settings > Models, or run: ollama pull {model}"
                ),
            ),
            _ if detail.contains("does not support") => {
                CoreError::new("unsupported", format!("This model can't do that: {detail}"))
            }
            _ if detail.is_empty() => {
                CoreError::new("provider_error", format!("Ollama returned an error ({}).", status.as_u16()))
            }
            _ => CoreError::new("provider_error", format!("Ollama returned an error: {detail}")),
        }
    }

    fn body(request: &ChatRequest) -> Value {
        let mut messages = vec![json!({ "role": "system", "content": request.system })];
        for m in &request.messages {
            match m {
                ChatMessage::User { text, images } => {
                    let mut v = json!({ "role": "user", "content": text });
                    if !images.is_empty() {
                        v["images"] = images.iter().map(|i| i.base64()).collect();
                    }
                    messages.push(v);
                }
                ChatMessage::Assistant { raw: Some(raw), .. } => messages.push(raw.clone()),
                ChatMessage::Assistant { text, .. } => messages.push(json!({ "role": "assistant", "content": text })),
                ChatMessage::ToolResults(results) => {
                    for r in results {
                        let mut v = json!({ "role": "tool", "tool_name": r.name, "content": r.content });
                        if let Some(image) = &r.image {
                            v["images"] = json!([image.base64()]);
                        }
                        messages.push(v);
                    }
                }
            }
        }
        let mut body = json!({
            "model": request.model,
            "messages": messages,
            "stream": true,
            "options": { "num_ctx": request.context_tokens, "num_predict": request.max_output_tokens },
        });
        if let Some(think) = request.think {
            body["think"] = think.into();
        }
        if !request.tools.is_empty() {
            body["tools"] = request
                .tools
                .iter()
                .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.schema } }))
                .collect();
        }
        body
    }
}

#[async_trait]
impl Provider for Ollama {
    async fn models(&self) -> Result<Vec<ModelInfo>, CoreError> {
        let response = self
            .http
            .get(format!("{}/api/tags", self.base))
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| self.unreachable(&e))?;
        if !response.status().is_success() {
            return Err(Self::failure("", response).await);
        }
        let tags: Tags = read_json(response, 8 * 1024 * 1024).await.ok_or_else(|| {
            CoreError::new("provider_error", "Something answered at that address, but it doesn't look like Ollama.")
        })?;
        Ok(tags
            .models
            .into_iter()
            .map(|t| {
                let has = |c: &str| t.capabilities.as_ref().is_some_and(|all| all.iter().any(|x| x == c));
                // Ollama can forward a "local" model to its own servers.
                let remote = t.remote_host.as_deref().is_some_and(|h| !h.is_empty())
                    || t.remote_model.as_deref().is_some_and(|m| !m.is_empty())
                    || t.name.ends_with("-cloud")
                    || t.name.ends_with(":cloud");
                ModelInfo {
                    vision: has("vision"),
                    tools: has("tools"),
                    thinking: has("thinking"),
                    destination: match (remote, self.loopback) {
                        (true, _) => Destination::Cloud,
                        (false, true) => Destination::Local,
                        (false, false) => Destination::Network,
                    },
                    context: t.details.context_length,
                    label: match t.details.parameter_size {
                        Some(size) if !size.is_empty() => format!("{} ({size})", t.name),
                        _ => t.name.clone(),
                    },
                    id: t.name,
                }
            })
            .collect())
    }

    async fn chat(&self, request: &ChatRequest, sink: Sink<'_>) -> Result<Turn, CoreError> {
        let send = self.http.post(format!("{}/api/chat", self.base)).json(&Self::body(request)).send();
        let response = tokio::time::timeout(FIRST_BYTE, send)
            .await
            .map_err(|_| CoreError::new("timeout", "The model took too long to start. Try a smaller model."))?
            .map_err(|e| self.unreachable(&e))?;
        if !response.status().is_success() {
            return Err(Self::failure(&request.model, response).await);
        }

        let incomplete = || CoreError::new("incomplete", "The reply was cut off before it finished. Try again.");
        let mut stream = response.bytes_stream();
        let (mut buffer, mut text, mut thinking) = (Vec::<u8>::new(), String::new(), String::new());
        let mut calls: Vec<ToolCall> = vec![];
        loop {
            let next = tokio::time::timeout(IDLE, stream.next())
                .await
                .map_err(|_| CoreError::new("timeout", "The model stopped responding. Try again."))?;
            let Some(bytes) = next else { return Err(incomplete()) };
            buffer.extend_from_slice(&bytes.map_err(|_| incomplete())?);
            if buffer.len() > MAX_LINE {
                return Err(CoreError::new("provider_error", "Ollama sent a reply Sidekick couldn't read."));
            }
            while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buffer.drain(..=end).collect();
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                let chunk: Chunk = serde_json::from_slice(&line)
                    .map_err(|_| CoreError::new("provider_error", "Ollama sent a reply Sidekick couldn't read."))?;
                if let Some(error) = chunk.error {
                    return Err(CoreError::new(
                        "provider_error",
                        format!("Ollama stopped with an error: {}", crate::context::clip(&error, 300).0),
                    ));
                }
                if let Some(m) = chunk.message {
                    if let Some(t) = m.thinking.filter(|t| !t.is_empty()) {
                        if thinking.len() > MAX_LINE {
                            return Err(CoreError::new(
                                "too_long",
                                "The model kept thinking without answering, so Sidekick stopped it.",
                            ));
                        }
                        thinking.push_str(&t);
                        sink(StreamEvent::Thinking);
                    }
                    if !m.content.is_empty() {
                        text.push_str(&m.content);
                        sink(StreamEvent::Text(m.content));
                    }
                    for c in m.tool_calls {
                        let id = c.id.filter(|i| !i.is_empty()).unwrap_or_else(|| format!("call_{}", calls.len()));
                        calls.push(ToolCall { id, name: c.function.name, args: c.function.arguments });
                    }
                }
                if chunk.done {
                    let stop = match (calls.is_empty(), chunk.done_reason.as_deref()) {
                        (_, Some("length")) => Stop::MaxTokens,
                        (false, _) => Stop::ToolUse,
                        _ => Stop::End,
                    };
                    let mut raw = json!({ "role": "assistant", "content": text });
                    if !thinking.is_empty() {
                        raw["thinking"] = thinking.into();
                    }
                    if !calls.is_empty() {
                        raw["tool_calls"] = calls
                            .iter()
                            .map(|c| json!({ "id": c.id, "function": { "name": c.name, "arguments": c.args } }))
                            .collect();
                    }
                    return Ok(Turn { text, calls, raw: Some(raw), stop });
                }
            }
        }
    }
}
