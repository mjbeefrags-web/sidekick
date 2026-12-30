//! Talks to a real Ollama on this PC. Run with:
//!   $env:SIDEKICK_TEST_MODEL = "qwen3:8b"; cargo test -p sidekick-core --test live_ollama -- --ignored --nocapture

mod support;

use sidekick_core::{
    permissions::{Mode, approvals::Decision},
    persistence::conversations::Status,
    settings::{DEFAULT_OLLAMA_URL, ProviderKind, Settings},
    tools::ToolName,
};
use support::Harness;

fn harness() -> Harness {
    let model = std::env::var("SIDEKICK_TEST_MODEL").expect("set SIDEKICK_TEST_MODEL to an installed model");
    Harness::new(Settings {
        provider: ProviderKind::Ollama,
        ollama_url: DEFAULT_OLLAMA_URL.into(),
        ollama_model: model,
        ..Default::default()
    })
}

#[tokio::test]
#[ignore = "needs a running Ollama"]
async fn answers_a_question() {
    let mut h = harness();
    h.send("Reply with exactly one word: ready", Mode::Ask).await.unwrap();
    let m = tokio::time::timeout(std::time::Duration::from_secs(240), wait(&mut h)).await.unwrap();
    println!("{:?}: {}", m.status, m.content);
    assert_eq!(m.status, Status::Complete);
    assert!(m.content.to_lowercase().contains("ready"));
}

#[tokio::test]
#[ignore = "needs a running Ollama"]
async fn uses_a_tool_with_approval() {
    let mut h = harness();
    h.send("Create a note titled Groceries with the text: milk, eggs", Mode::Do).await.unwrap();
    let p = loop {
        if let Some(p) = h.engine.approvals().into_iter().next() {
            break p;
        }
        assert!(!h.engine.running().is_empty(), "the model finished without using the tool");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    };
    assert_eq!(p.tool, ToolName::CreateNote);
    println!("proposed: {:?}", p.details);
    h.engine.respond(&p.id, &p.fingerprint, Decision::Approve).unwrap();
    let m = wait(&mut h).await;
    println!("{:?}: {}", m.status, m.content);
    assert_eq!(h.engine.store().notes().unwrap()[0].title, "Groceries");
}

async fn wait(h: &mut Harness) -> sidekick_core::persistence::conversations::Message {
    while !h.engine.running().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let id = h.engine.store().conversations("", 1).unwrap()[0].id.clone();
    h.engine.conversation(&id).unwrap().messages.pop().unwrap()
}
