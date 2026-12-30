//! Checks the Claude adapter against a local server that speaks the Messages API. No request
//! leaves this PC and no key is needed.

mod support;

use serde_json::{Value, json};
use sidekick_core::{
    ai::{ChatMessage, ChatRequest, Provider, Stop, StreamEvent, ToolResult, anthropic::Claude},
    secret::Secret,
    tools::ToolName,
};
use support::{Reply, Server};

fn request(messages: Vec<ChatMessage>) -> ChatRequest {
    ChatRequest {
        model: "claude-opus-5-6".into(),
        system: "Be brief.".into(),
        messages,
        tools: vec![ToolName::OpenUrl.definition(), ToolName::GetSystemStatus.definition()],
        max_output_tokens: 16_000,
        context_tokens: 200_000,
        think: None,
    }
}

fn user(text: &str) -> ChatMessage {
    ChatMessage::User { text: text.into(), images: vec![] }
}

fn stream(blocks: Vec<Vec<Value>>, stop: &str) -> Reply {
    let mut events = vec![json!({ "type": "message_start", "message": {
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6", "content": [],
        "stop_reason": null, "stop_sequence": null, "usage": { "input_tokens": 1, "output_tokens": 1 } } })];
    for (i, parts) in blocks.into_iter().enumerate() {
        events.push(json!({ "type": "content_block_start", "index": i, "content_block": parts[0] }));
        for delta in &parts[1..] {
            events.push(json!({ "type": "content_block_delta", "index": i, "delta": delta }));
        }
        events.push(json!({ "type": "content_block_stop", "index": i }));
    }
    events.push(json!({ "type": "message_delta", "delta": { "stop_reason": stop, "stop_sequence": null }, "usage": { "output_tokens": 5 } }));
    events.push(json!({ "type": "message_stop" }));
    Reply::sse(events)
}

async fn server(script: Vec<Reply>) -> (Server, Claude) {
    let s = Server::start(Value::Null, script).await;
    let c = Claude::build(&Secret::new("sk-ant-test-key-000000"), Some(&s.url)).unwrap();
    (s, c)
}

#[tokio::test]
async fn streams_text_and_sends_the_documented_request() {
    let (s, c) = server(vec![stream(
        vec![vec![
            json!({ "type": "text", "text": "" }),
            json!({ "type": "text_delta", "text": "Hel" }),
            json!({ "type": "text_delta", "text": "lo" }),
        ]],
        "end_turn",
    )])
    .await;
    let mut seen = vec![];
    let turn = c.chat(&request(vec![user("Hi")]), &mut |e| seen.push(e)).await.unwrap();
    assert_eq!((turn.text.as_str(), turn.stop), ("Hello", Stop::End));
    assert_eq!(seen, [StreamEvent::Text("Hel".into()), StreamEvent::Text("lo".into())]);
    let sent = &s.sent()[0];
    assert!(sent.path.starts_with("/v1/messages"));
    assert!(sent.headers.to_lowercase().contains("authorization: bearer sk-ant-test-key-000000"), "{}", sent.headers);
    assert_eq!(sent.body["stream"], true);
    for rejected in ["temperature", "top_p", "top_k", "thinking"] {
        assert!(sent.body.get(rejected).is_none(), "{rejected} must not be sent");
    }
}

#[tokio::test]
async fn a_tool_loop_replays_signed_thinking_unchanged() {
    let (s, c) = server(vec![
        stream(
            vec![
                vec![
                    json!({ "type": "thinking", "thinking": "", "signature": "" }),
                    json!({ "type": "signature_delta", "signature": "sig-abc" }),
                ],
                vec![
                    json!({ "type": "tool_use", "id": "toolu_1", "name": "open_url", "input": {} }),
                    json!({ "type": "input_json_delta", "partial_json": "{\"url\":\"https:" }),
                    json!({ "type": "input_json_delta", "partial_json": "//example.com\"}" }),
                ],
            ],
            "tool_use",
        ),
        stream(vec![vec![json!({ "type": "text", "text": "" }), json!({ "type": "text_delta", "text": "Done" })]], "end_turn"),
    ])
    .await;
    let mut seen = vec![];
    let first = c.chat(&request(vec![user("Open it")]), &mut |e| seen.push(e)).await.unwrap();
    assert_eq!(seen, [StreamEvent::Thinking]);
    assert_eq!(first.stop, Stop::ToolUse);
    assert_eq!(first.calls[0].args, json!({ "url": "https://example.com" }));
    let result =
        ToolResult { call_id: "toolu_1".into(), name: "open_url".into(), content: "ok".into(), is_error: false, image: None };
    let messages = vec![
        user("Open it"),
        ChatMessage::Assistant { text: first.text, calls: first.calls, raw: first.raw },
        ChatMessage::ToolResults(vec![result]),
    ];
    assert_eq!(c.chat(&request(messages), &mut |_| {}).await.unwrap().text, "Done");
    let (one, two) = (&s.sent()[0].body, &s.sent()[1].body);
    assert_eq!(one["messages"][0], two["messages"][0], "history must be append-only");
    assert_eq!((&one["system"], &one["tools"]), (&two["system"], &two["tools"]));
    let replayed = &two["messages"][1]["content"];
    assert_eq!(replayed[0]["signature"], "sig-abc");
    assert_eq!(replayed[1]["input"], json!({ "url": "https://example.com" }));
    assert_eq!(two["messages"][2]["content"][0]["tool_use_id"], "toolu_1");
}

#[tokio::test]
async fn calls_in_cut_off_or_declined_replies_are_never_returned() {
    for (stop, expected) in [("max_tokens", Stop::MaxTokens), ("refusal", Stop::Refused)] {
        let block = vec![
            json!({ "type": "tool_use", "id": "t", "name": "open_url", "input": {} }),
            json!({ "type": "input_json_delta", "partial_json": "{\"url\":\"https://example.com\"}" }),
        ];
        let (_s, c) = server(vec![stream(vec![block], stop)]).await;
        let turn = c.chat(&request(vec![user("x")]), &mut |_| {}).await.unwrap();
        assert_eq!(turn.stop, expected);
        assert!(turn.calls.is_empty());
    }
}

#[tokio::test]
async fn api_errors_become_clear_messages_without_the_key() {
    let body = |t: &str, m: &str| json!({ "type": "error", "error": { "type": t, "message": m } });
    for (status, kind, message, code) in [
        (401, "authentication_error", "invalid x-api-key", "bad_key"),
        (404, "not_found_error", "model", "model_missing"),
        (429, "rate_limit_error", "slow down", "rate_limited"),
        (529, "overloaded_error", "busy", "overloaded"),
        (400, "invalid_request_error", "Your credit balance is too low", "no_credit"),
    ] {
        let (_s, c) = server(vec![Reply::json(status, body(kind, message))]).await;
        let e = c.chat(&request(vec![user("x")]), &mut |_| {}).await.unwrap_err();
        assert_eq!(e.code, code, "{status}");
        assert!(!e.message.contains("sk-ant"));
    }
}

#[tokio::test]
async fn a_dropped_or_failed_stream_is_an_error() {
    let mut cut =
        stream(vec![vec![json!({ "type": "text", "text": "" }), json!({ "type": "text_delta", "text": "Half" })]], "end_turn");
    cut.chunks.truncate(3);
    let (_s, c) = server(vec![cut]).await;
    assert!(c.chat(&request(vec![user("x")]), &mut |_| {}).await.is_err());

    let mut failed = stream(vec![], "end_turn");
    failed.chunks.truncate(1);
    failed.chunks.push(
        "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n"
            .into(),
    );
    let (_s, c) = server(vec![failed]).await;
    assert_eq!(c.chat(&request(vec![user("x")]), &mut |_| {}).await.unwrap_err().code, "overloaded");
}
