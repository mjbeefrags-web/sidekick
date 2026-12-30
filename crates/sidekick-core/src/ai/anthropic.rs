//! Claude through Anthropic's official Rust SDK.
//!
//! The SDK is young (beta), so its use is confined to this file.

use std::time::Duration;

use ::anthropic::{
    ApiErrorKind, CallError, Client, StreamError,
    types::{
        beta::messages::{
            BetaCacheControl, BetaCacheControlEphemeral, BetaContentBlockStartEventContentBlock, BetaFallbacksParam,
            BetaMessageParam, BetaMessageStreamEvent, BetaToolUnion, MessageCreateParams,
        },
        models::ModelListParams,
    },
};
use async_trait::async_trait;
use serde_json::{Value, json};

use super::*;
use crate::secret::Secret;

pub struct Claude {
    client: Client,
}

/// Models that accept server-side fallback, which answers with another Claude model when a safety
/// classifier declines a request by mistake.
fn supports_fallback(model: &str) -> bool {
    ["claude-opus-5", "claude-fable-5", "claude-sonnet-5-5", "claude-sonnet-5-6"].iter().any(|p| model.starts_with(p))
}

impl Claude {
    pub fn new(key: &Secret) -> Result<Self, CoreError> {
        Self::build(key, None)
    }

    /// `base_url` exists for tests against a local server. The app always uses the default.
    pub fn build(key: &Secret, base_url: Option<&str>) -> Result<Self, CoreError> {
        // `builder()` ignores environment variables, so nothing outside Settings can redirect
        // requests or swap the key.
        let mut builder = Client::builder()
            .api_key(key.expose())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(120))
            .read_timeout(Duration::from_secs(120))
            .max_redirects(0)
            .max_retries(2);
        if let Some(url) = base_url {
            builder = builder.base_url(url).max_retries(0);
        }
        let client = builder.build().map_err(|_| CoreError::new("bad_key", "That API key isn't in a valid format."))?;
        Ok(Self { client })
    }

    fn params(request: &ChatRequest) -> Result<MessageCreateParams, CoreError> {
        let mut messages = Vec::with_capacity(request.messages.len());
        for m in &request.messages {
            messages.push(
                BetaMessageParam::try_from(message_json(m))
                    .map_err(|_| CoreError::new("provider_error", "The conversation couldn't be prepared for Claude."))?,
            );
        }
        let mut params = MessageCreateParams::new(request.model.as_str(), messages, i64::from(request.max_output_tokens))
            .system(request.system.as_str())
            .cache_control(BetaCacheControl::Ephemeral(BetaCacheControlEphemeral::new()));
        for t in &request.tools {
            let tool = json!({ "name": t.name, "description": t.description, "input_schema": t.schema });
            params = params.add_tool(
                BetaToolUnion::try_from(tool)
                    .map_err(|_| CoreError::new("provider_error", "A tool couldn't be described to Claude."))?,
            );
        }
        if supports_fallback(&request.model) {
            params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default);
        }
        Ok(params)
    }
}

fn image_json(image: &Image) -> Value {
    json!({ "type": "image", "source": { "type": "base64", "media_type": image.media_type, "data": image.base64() } })
}

fn message_json(m: &ChatMessage) -> Value {
    match m {
        ChatMessage::User { text, images } => {
            let mut content: Vec<Value> = images.iter().map(|i| image_json(i)).collect();
            content.push(json!({ "type": "text", "text": text }));
            json!({ "role": "user", "content": content })
        }
        // Thinking blocks are signed and tied to this exact history, so they go back untouched.
        ChatMessage::Assistant { raw: Some(content), .. } => json!({ "role": "assistant", "content": content }),
        ChatMessage::Assistant { text, .. } => json!({ "role": "assistant", "content": [{ "type": "text", "text": text }] }),
        ChatMessage::ToolResults(results) => {
            let blocks: Vec<Value> = results
                .iter()
                .map(|r| {
                    let mut content = vec![json!({ "type": "text", "text": r.content })];
                    content.extend(r.image.iter().map(|i| image_json(i)));
                    json!({ "type": "tool_result", "tool_use_id": r.call_id, "is_error": r.is_error, "content": content })
                })
                .collect();
            json!({ "role": "user", "content": blocks })
        }
    }
}

/// Removes what the API rejects when a message is sent back: empty text, and the thinking and tool
/// calls of a model that declined before a fallback model took over.
fn replayable(content: Vec<Value>) -> Vec<Value> {
    let fallback = content.iter().rposition(|b| b["type"] == "fallback");
    content
        .into_iter()
        .enumerate()
        .filter(|(i, b)| {
            let kind = b["type"].as_str().unwrap_or_default();
            let superseded = fallback.is_some_and(|f| *i < f) && matches!(kind, "thinking" | "redacted_thinking" | "tool_use");
            let empty = kind == "text" && b["text"].as_str().is_none_or(str::is_empty);
            !superseded && !empty
        })
        .map(|(_, b)| b)
        .collect()
}

fn api_failure(kind: ApiErrorKind, message: Option<&str>) -> CoreError {
    tracing::warn!(?kind, "claude returned an error");
    let detail = crate::context::clip(message.unwrap_or_default(), 300).0;
    match kind {
        ApiErrorKind::Authentication => {
            CoreError::new("bad_key", "Claude didn't accept the API key. Check it in Settings > AI providers.")
        }
        ApiErrorKind::PermissionDenied => CoreError::new("bad_key", "This API key isn't allowed to use that model."),
        ApiErrorKind::NotFound => CoreError::new(
            "model_missing",
            "Claude doesn't offer that model to this account. Choose another in Settings > Models.",
        ),
        ApiErrorKind::RateLimit => {
            CoreError::new("rate_limited", "Claude's rate limit was reached. Wait a moment, then try again.")
        }
        ApiErrorKind::Overloaded | ApiErrorKind::ServiceUnavailable => {
            CoreError::new("overloaded", "Claude is overloaded right now. Try again in a moment.")
        }
        ApiErrorKind::ContentTooLarge => {
            CoreError::new("context_too_long", "That's too much to send at once. Remove an attachment.")
        }
        _ if detail.contains("credit balance") => CoreError::new(
            "no_credit",
            "This Anthropic account has no credit left. Add credit in the Claude Console, then try again.",
        ),
        _ if detail.is_empty() => CoreError::new("provider_error", "Claude returned an error. Try again."),
        _ => CoreError::new("provider_error", format!("Claude returned an error: {detail}")),
    }
}

fn offline() -> CoreError {
    CoreError::new("provider_offline", "Sidekick can't reach Claude. Check your internet connection, then try again.")
}

fn timeout() -> CoreError {
    CoreError::new("timeout", "Claude took too long to respond. Try again.")
}

fn call_failure(e: CallError) -> CoreError {
    match e {
        CallError::Api(e) => api_failure(e.kind(), e.message()),
        CallError::Timeout(_) => timeout(),
        CallError::Connection(_) => offline(),
        _ => CoreError::new("provider_error", "Claude's reply couldn't be read. Try again."),
    }
}

fn stream_failure(e: StreamError) -> CoreError {
    match e {
        StreamError::Event(e) => api_failure(e.kind(), e.message()),
        StreamError::Timeout(_) => timeout(),
        StreamError::Connection(_) => {
            CoreError::new("incomplete", "The connection dropped before the reply finished. Try again.")
        }
        _ => CoreError::new("incomplete", "The reply was cut off before it finished. Try again."),
    }
}

#[async_trait]
impl Provider for Claude {
    async fn models(&self) -> Result<Vec<ModelInfo>, CoreError> {
        let page = self.client.models().list(ModelListParams::new().limit(100)).await.map_err(call_failure)?;
        Ok(page
            .data
            .iter()
            .map(|m| {
                let caps = m.capabilities.as_ref().and_then(|c| serde_json::to_value(c).ok()).unwrap_or_default();
                ModelInfo {
                    id: m.id.clone(),
                    label: m.display_name.clone(),
                    vision: caps["image_input"]["supported"].as_bool().unwrap_or(true),
                    tools: true,
                    thinking: false,
                    destination: Destination::Cloud,
                    context: m.max_input_tokens.and_then(|t| u32::try_from(t).ok()),
                }
            })
            .collect())
    }

    async fn chat(&self, request: &ChatRequest, sink: Sink<'_>) -> Result<Turn, CoreError> {
        let params = Self::params(request)?;
        let mut stream = self.client.beta().messages().create_stream(params).accumulate().await.map_err(call_failure)?;
        while let Some(event) = stream.try_next().await.map_err(stream_failure)? {
            if let Some(text) = event.text_delta() {
                sink(StreamEvent::Text(text.to_owned()));
            } else if let BetaMessageStreamEvent::ContentBlockStart(start) = &event
                && matches!(start.content_block, BetaContentBlockStartEventContentBlock::Thinking(_))
            {
                sink(StreamEvent::Thinking);
            }
        }
        let message = stream.final_message().await.map_err(stream_failure)?;
        let message = serde_json::to_value(&message)?;
        let stop = match message["stop_reason"].as_str() {
            Some("end_turn" | "stop_sequence") => Stop::End,
            Some("tool_use") => Stop::ToolUse,
            Some("max_tokens" | "model_context_window_exceeded") => Stop::MaxTokens,
            Some("refusal") => Stop::Refused,
            _ => return Err(CoreError::new("incomplete", "Claude stopped before finishing the reply. Try again.")),
        };
        let content = replayable(message["content"].as_array().cloned().unwrap_or_default());
        let text = content.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
        let calls = if stop == Stop::ToolUse {
            content
                .iter()
                .filter(|b| b["type"] == "tool_use")
                .map(|b| ToolCall {
                    id: b["id"].as_str().unwrap_or_default().into(),
                    name: b["name"].as_str().unwrap_or_default().into(),
                    args: b["input"].clone(),
                })
                .collect()
        } else {
            // A call in a reply that was cut off or declined may be incomplete, so none is run.
            vec![]
        };
        Ok(Turn { text, calls, raw: Some(content.into()), stop })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_replies_drop_the_declined_models_blocks() {
        let kept = replayable(vec![
            json!({ "type": "thinking", "thinking": "", "signature": "a" }),
            json!({ "type": "tool_use", "id": "1", "name": "x", "input": {} }),
            json!({ "type": "fallback" }),
            json!({ "type": "thinking", "thinking": "", "signature": "b" }),
            json!({ "type": "text", "text": "" }),
            json!({ "type": "text", "text": "hi" }),
        ]);
        let kinds: Vec<_> = kept.iter().map(|b| b["type"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["fallback", "thinking", "text"]);
        assert_eq!(kept[1]["signature"], "b");
    }
}
