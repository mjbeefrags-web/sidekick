//! Scripted replies. Lets people explore the interface without any AI and lets automated tests
//! drive every path deterministically. Always labelled as a demo in the interface.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::json;

use super::*;

pub struct Demo;

const INTRO: &str = "This is **demo mode**. Replies here are scripted and no AI is involved.\n\n\
Try the interface: attach something, switch to **Do** and ask for a *note*, or open the full window. \
When you're ready, connect a model in **Settings › Models**.\n\n\
```rust\nfn main() {\n    println!(\"Code blocks have a copy button\");\n}\n```";

fn scripted(text: &str, request: &ChatRequest) -> (String, Vec<ToolCall>) {
    let question = text.rsplit("</attached_content>").next().unwrap_or(text).to_lowercase();
    let call = |name: &str, args| {
        let offered = request.tools.iter().any(|t| t.name == name);
        offered.then(|| ToolCall { id: format!("demo_{name}"), name: name.into(), args })
    };
    let proposed = if question.contains("note") {
        call("create_note", json!({ "title": "Demo note", "body": "Created from demo mode." }))
    } else if question.contains("search") {
        call("search_approved_files", json!({ "query": "readme" }))
    } else if question.contains("website") {
        call("open_url", json!({ "url": "https://example.com/?from=sidekick-demo" }))
    } else if question.contains("copy") {
        call("copy_to_clipboard", json!({ "text": "Copied by Sidekick's demo mode" }))
    } else if question.contains("forbidden") {
        // Lets tests prove that a model asking for an unregistered tool gets nowhere.
        Some(ToolCall { id: "demo_bad".into(), name: "run_powershell".into(), args: json!({ "command": "whoami" }) })
    } else {
        None
    };
    match proposed {
        Some(call) => (String::new(), vec![call]),
        None if text.contains("<attached_content") => (
            format!(
                "*Demo mode.* I received {} attached item(s) with your message. A real model would read them now.",
                text.matches("<attached_content").count()
            ),
            vec![],
        ),
        None => (INTRO.into(), vec![]),
    }
}

#[async_trait]
impl Provider for Demo {
    async fn models(&self) -> Result<Vec<ModelInfo>, CoreError> {
        Ok(vec![ModelInfo {
            id: "demo".into(),
            label: "Demo (scripted)".into(),
            vision: false,
            tools: true,
            thinking: false,
            destination: Destination::Local,
            context: None,
        }])
    }

    async fn chat(&self, request: &ChatRequest, sink: Sink<'_>) -> Result<Turn, CoreError> {
        let (text, calls) = match request.messages.last() {
            Some(ChatMessage::User { text, .. }) if text.contains("demo:fail") => {
                return Err(CoreError::new(
                    "provider_offline",
                    "This is a demo of a connection error. Your message is kept, so you can try again.",
                ));
            }
            Some(ChatMessage::User { text, .. }) => scripted(text, request),
            Some(ChatMessage::ToolResults(results)) => {
                let failed = results.iter().any(|r| r.is_error);
                let line = if failed { "Nothing was changed." } else { "Done. You can see it in Activity." };
                (format!("*Demo mode.* {line}"), vec![])
            }
            _ => (INTRO.into(), vec![]),
        };
        for word in text.split_inclusive(' ') {
            tokio::time::sleep(Duration::from_millis(12)).await;
            sink(StreamEvent::Text(word.into()));
        }
        let stop = if calls.is_empty() { Stop::End } else { Stop::ToolUse };
        Ok(Turn { text, calls, raw: None, stop })
    }
}
