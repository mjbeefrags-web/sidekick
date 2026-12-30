//! The bounded loop between a model and the tools.
//!
//! The model proposes; this code disposes. Every call is matched against the compiled-in
//! registry, validated, checked against mode and settings, shown for approval if needed, checked
//! again, and only then run. Turns, calls and time are all limited, and the user can stop it at
//! any point.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use tokio::{sync::mpsc, time::interval};
use tokio_util::sync::CancellationToken;

use crate::{
    CoreError,
    ai::{ChatMessage, ChatRequest, Destination, Provider, Stop, StreamEvent, ToolCall, ToolResult, Turn},
    context::{clip, visible::reveal},
    events::{EventSink, Phase, UiEvent},
    new_id, now_ms,
    permissions::{
        Mode, Risk, Verdict,
        approvals::{APPROVAL_TTL, Approvals, Decision, Proposal, fingerprint},
        decide,
    },
    persistence::{
        Store,
        activity::{ActivityEntry, risk_text},
        conversations::{Message, Status},
    },
    platform::Platform,
    tools::{Action, ToolContext, ToolName},
};

pub const MAX_TURNS: usize = 8;
pub const MAX_CALLS_PER_TURN: usize = 6;
pub const MAX_CALLS_PER_RUN: usize = 16;
/// Working time. Waiting for the user to decide doesn't count.
pub const MAX_RUN_TIME: Duration = Duration::from_secs(10 * 60);
const MAX_RESULT_CHARS: usize = 24_000;
const MAX_REPLY_CHARS: usize = 200_000;

/// Text of replies that are still arriving, so a window opened mid-reply can show all of it.
pub type Live = Arc<Mutex<HashMap<String, String>>>;

pub struct Services {
    pub store: Arc<Store>,
    pub platform: Arc<dyn Platform>,
    pub approvals: Arc<Approvals>,
    pub events: Arc<dyn EventSink>,
    pub live: Live,
}

pub struct RunInput {
    pub conversation_id: String,
    pub message_id: String,
    pub mode: Mode,
    pub provider: Arc<dyn Provider>,
    pub request: ChatRequest,
    pub destination: Destination,
    /// How the provider is named to the user, for example "Claude".
    pub provider_name: String,
    pub vision: bool,
    pub budget_chars: usize,
    /// Labels of attached content that someone else may have written.
    pub untrusted: Vec<String>,
}

enum End {
    Done,
    /// Finished, with something the user should know.
    Noted(&'static str, String),
    Stopped,
    Failed(CoreError),
}

struct Run<'a> {
    s: &'a Services,
    input: RunInput,
    cancel: CancellationToken,
    text: String,
    waited: Duration,
    calls: HashMap<ToolName, u32>,
    total_calls: usize,
}

/// Runs one reply to its end and stores the result. Never panics on provider or tool failures.
pub async fn run(s: &Services, input: RunInput, cancel: CancellationToken) -> Option<Message> {
    let message_id = input.message_id.clone();
    let conversation_id = input.conversation_id.clone();
    let started = Instant::now();
    let mut run = Run { s, input, cancel, text: String::new(), waited: Duration::ZERO, calls: HashMap::new(), total_calls: 0 };
    let end = run.drive().await;
    let text = run.text.trim_end();
    let (status, error) = match &end {
        End::Done => (Status::Complete, None),
        End::Noted(code, message) => (Status::Complete, Some((*code, message.as_str()))),
        End::Stopped => (Status::Stopped, None),
        End::Failed(e) => (Status::Failed, Some((e.code, e.message.as_str()))),
    };
    tracing::info!(
        ?status,
        code = error.map(|e| e.0),
        tool_calls = run.total_calls,
        ms = started.elapsed().as_millis() as u64,
        "reply finished"
    );
    let saved = s.store.finish_message(&message_id, text, status, error);
    s.live.lock().unwrap().remove(&message_id);
    match saved {
        Ok(message) => {
            s.events.emit(UiEvent::RunFinished { conversation_id, message: message.clone() });
            Some(message)
        }
        Err(_) => {
            // The conversation was deleted while the reply was arriving.
            s.events.emit(UiEvent::ConversationsChanged);
            None
        }
    }
}

impl Run<'_> {
    fn phase(&self, phase: Phase) {
        self.s.events.emit(UiEvent::Phase {
            conversation_id: self.input.conversation_id.clone(),
            message_id: self.input.message_id.clone(),
            phase,
        });
    }

    fn append(&mut self, text: &str) {
        // JavaScript counts UTF-16 units, so offsets are given in those.
        let offset = self.text.encode_utf16().count();
        self.text.push_str(text);
        self.s.live.lock().unwrap().insert(self.input.message_id.clone(), self.text.clone());
        self.s.events.emit(UiEvent::Delta {
            conversation_id: self.input.conversation_id.clone(),
            message_id: self.input.message_id.clone(),
            offset,
            text: text.to_owned(),
        });
    }

    async fn drive(&mut self) -> End {
        let started = Instant::now();
        for turn_number in 0.. {
            if turn_number == MAX_TURNS {
                return End::Noted(
                    "step_limit",
                    format!("Sidekick stopped after {MAX_TURNS} steps. Send another message to continue."),
                );
            }
            if started.elapsed().saturating_sub(self.waited) > MAX_RUN_TIME {
                return End::Noted("time_limit", "Sidekick stopped because this was taking too long.".into());
            }
            self.phase(Phase::Connecting);
            let left = (MAX_RUN_TIME + self.waited).saturating_sub(started.elapsed());
            let turn = match self.model_turn(left).await {
                Ok(Some(turn)) => turn,
                Ok(None) => return End::Stopped,
                Err(e) => return End::Failed(e),
            };
            match turn.stop {
                Stop::ToolUse if !turn.calls.is_empty() => {}
                Stop::Refused => {
                    return End::Failed(CoreError::new("refused", "The model declined to answer this. Rephrasing may help."));
                }
                Stop::MaxTokens => {
                    return End::Noted("cut_off", "The reply reached its length limit. Ask Sidekick to continue.".into());
                }
                _ if self.text.trim().is_empty() => {
                    return End::Failed(CoreError::new("empty_reply", "The model returned an empty reply. Try again."));
                }
                _ => return End::Done,
            }
            let calls = turn.calls;
            self.input.request.messages.push(ChatMessage::Assistant { text: turn.text, calls: calls.clone(), raw: turn.raw });
            let mut results = Vec::with_capacity(calls.len());
            for (i, call) in calls.iter().enumerate() {
                let result = if i < MAX_CALLS_PER_TURN && self.total_calls < MAX_CALLS_PER_RUN {
                    self.total_calls += 1;
                    self.handle(call).await
                } else {
                    Some(refusal(call, "Too many tool calls. Answer with what you have."))
                };
                match result {
                    Some(r) => results.push(r),
                    None => return End::Stopped,
                }
            }
            self.fit(&mut results);
            self.input.request.messages.push(ChatMessage::ToolResults(results));
        }
        unreachable!("the loop returns at MAX_TURNS")
    }

    /// Keeps results within what the model can still take in.
    fn fit(&self, results: &mut [ToolResult]) {
        let used: usize = self.input.request.messages.iter().map(ChatMessage::chars).sum();
        let share = self.input.budget_chars.saturating_sub(used) / results.len().max(1);
        for r in results {
            let (content, cut) = clip(&r.content, share.clamp(400, MAX_RESULT_CHARS));
            r.content = if cut { format!("{content}\n[Cut off here. Ask for a smaller part.]") } else { content };
        }
    }

    /// One model reply. `None` means the user stopped it.
    async fn model_turn(&mut self, left: Duration) -> Result<Option<Turn>, CoreError> {
        if !self.text.is_empty() && !self.text.ends_with("\n\n") {
            self.append("\n\n");
        }
        let provider = self.input.provider.clone();
        let request = self.input.request.clone();
        let cancel = self.cancel.clone();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut sink = move |e: StreamEvent| {
            let _ = tx.send(e);
        };
        let chat = provider.chat(&request, &mut sink);
        tokio::pin!(chat);
        let deadline = tokio::time::sleep(left);
        tokio::pin!(deadline);
        // Text is passed on about 30 times a second instead of once per token.
        let mut tick = interval(Duration::from_millis(33));
        let mut save = interval(Duration::from_secs(2));
        let mut pending = String::new();
        let mut shown = Phase::Connecting;
        let outcome = loop {
            tokio::select! {
                biased;
                () = cancel.cancelled() => break Ok(None),
                () = &mut deadline => break Err(CoreError::new("time_limit", "Sidekick stopped because this was taking too long.")),
                Some(event) = rx.recv() => {
                    let next = match event {
                        StreamEvent::Thinking => Phase::Thinking,
                        StreamEvent::Text(t) => { pending.push_str(&t); Phase::Writing }
                    };
                    if next != shown {
                        shown = next;
                        self.phase(next);
                    }
                    if self.text.len() + pending.len() > MAX_REPLY_CHARS {
                        break Err(CoreError::new("too_long", "The reply grew too long, so Sidekick stopped it."));
                    }
                }
                result = &mut chat => {
                    while let Ok(event) = rx.try_recv() {
                        if let StreamEvent::Text(t) = event { pending.push_str(&t); }
                    }
                    break result.map(Some);
                }
                _ = tick.tick(), if !pending.is_empty() => {
                    let text = std::mem::take(&mut pending);
                    self.append(&text);
                }
                _ = save.tick(), if !self.text.is_empty() => {
                    let _ = self.s.store.save_partial(&self.input.message_id, &self.text);
                }
            }
        };
        if !pending.is_empty() {
            self.append(&pending);
        }
        outcome
    }

    fn entry(&self, tool: &str, risk: Risk, title: String, resource: String) -> ActivityEntry {
        ActivityEntry {
            id: new_id(),
            conversation_id: Some(self.input.conversation_id.clone()),
            message_id: Some(self.input.message_id.clone()),
            tool: tool.into(),
            risk: risk_text(risk).into(),
            title,
            resource,
            decision: "allowed".into(),
            outcome: "running".into(),
            detail: String::new(),
            started_at: now_ms(),
            finished_at: None,
        }
    }

    fn record(&self, entry: &ActivityEntry) {
        if self.s.store.record_activity(entry).is_err() {
            tracing::warn!("activity entry couldn't be saved");
        }
        self.s.events.emit(UiEvent::Step {
            conversation_id: self.input.conversation_id.clone(),
            message_id: self.input.message_id.clone(),
            step: entry.clone(),
        });
    }

    fn close(&self, mut entry: ActivityEntry, decision: &str, outcome: &str, detail: &str) {
        entry.decision = decision.into();
        entry.outcome = outcome.into();
        entry.detail = clip(detail, 300).0;
        entry.finished_at = Some(now_ms());
        self.record(&entry);
    }

    /// Takes one proposed call through every check. `None` means the user stopped the run.
    async fn handle(&mut self, call: &ToolCall) -> Option<ToolResult> {
        let Some(tool) = ToolName::parse(&call.name) else {
            let name = clip(&call.name, 60).0;
            let entry = self.entry("unknown", Risk::Sensitive, "Asked for something Sidekick can't do".into(), name);
            self.close(entry, "blocked", "not_run", "This isn't one of Sidekick's tools.");
            return Some(refusal(call, "There is no such tool."));
        };
        let spec = tool.spec();

        let used = self.calls.entry(tool).or_default();
        *used += 1;
        if *used > spec.max_calls_per_run {
            let entry = self.entry(tool.as_str(), spec.risk, spec.label.into(), String::new());
            self.close(entry, "blocked", "not_run", "The limit for one reply was reached.");
            return Some(refusal(call, "This tool was used too often. Answer with what you have."));
        }

        // First check: is this call valid and permitted at all?
        let action = match Action::prepare(tool, &call.args, &self.s.store) {
            Ok(a) => a,
            Err(e) => {
                let entry = self.entry(tool.as_str(), spec.risk, spec.label.into(), String::new());
                self.close(entry, "blocked", "not_run", &e.message);
                return Some(refusal(call, &e.message));
            }
        };
        let mut entry = self.entry(tool.as_str(), spec.risk, action.title.clone(), action.resource.clone());
        let settings = match self.s.store.settings() {
            Ok(s) => s,
            Err(e) => return Some(refusal(call, &e.message)),
        };
        let expected = fingerprint(&self.input.message_id, tool, &action.args, &action.resource, &action.location);
        match decide(self.input.mode, tool, action.policy_tool, &settings) {
            Verdict::Blocked(why) => {
                self.close(entry, "blocked", "not_run", why);
                return Some(refusal(call, why));
            }
            Verdict::Allowed => {}
            Verdict::NeedsApproval => {
                entry.decision = "waiting".into();
                self.record(&entry);
                match self.ask(&action, spec.risk, &expected).await {
                    Answer::Approved => entry.decision = "approved".into(),
                    Answer::Denied => {
                        self.close(entry, "denied", "not_run", "You declined this.");
                        return Some(refusal(call, "The user declined this. Don't try it another way."));
                    }
                    Answer::Expired => {
                        self.close(entry, "expired", "not_run", "Nobody answered in time.");
                        return Some(refusal(call, "The user didn't answer in time, so this wasn't done."));
                    }
                    Answer::Stopped => {
                        self.close(entry, "denied", "stopped", "You stopped this reply.");
                        return None;
                    }
                }
            }
        }

        // Second check, at the moment of use: settings, folders and links may have changed while
        // the approval was open, and what runs must be exactly what was approved.
        let decision = entry.decision.clone();
        let again = self.s.store.settings().and_then(|settings| {
            let action = Action::prepare(tool, &call.args, &self.s.store)?;
            if fingerprint(&self.input.message_id, tool, &action.args, &action.resource, &action.location) != expected {
                return Err(CoreError::denied("What this refers to changed after it was proposed, so it wasn't run."));
            }
            match decide(self.input.mode, tool, action.policy_tool, &settings) {
                Verdict::Blocked(why) => Err(CoreError::denied(why)),
                Verdict::NeedsApproval if decision != "approved" => {
                    Err(CoreError::denied("This now needs your approval, so it wasn't run."))
                }
                _ => Ok(action),
            }
        });
        let action = match again {
            Ok(a) => a,
            Err(e) => {
                self.close(entry, "blocked", "not_run", &e.message);
                return Some(refusal(call, &e.message));
            }
        };

        self.record(&entry);
        self.phase(Phase::UsingTool);
        let cx = ToolContext {
            store: self.s.store.clone(),
            platform: self.s.platform.clone(),
            conversation_id: self.input.conversation_id.clone(),
            vision: self.input.vision,
        };
        let ran = tokio::select! {
            biased;
            () = self.cancel.cancelled() => {
                self.close(entry, &decision, "stopped", "You stopped this reply.");
                return None;
            }
            ran = tokio::time::timeout(Duration::from_secs(spec.timeout_secs), action.run(&cx)) => ran,
        };
        match ran {
            Ok(Ok(output)) => {
                if action.untrusted_result && !self.input.untrusted.contains(&action.resource) {
                    self.input.untrusted.push(action.resource.clone());
                    // Kept with the reply, so clearing the activity history doesn't lose the warning.
                    if let Err(e) = self.s.store.add_source(&self.input.message_id, &action.resource) {
                        tracing::warn!(error = %e.message, "couldn't note what a reply read");
                    }
                }
                self.close(entry, &decision, "done", &output.summary);
                if spec.risk >= Risk::Reversible {
                    self.s.events.emit(UiEvent::DataChanged);
                }
                Some(ToolResult {
                    call_id: call.id.clone(),
                    name: call.name.clone(),
                    content: output.value.to_string(),
                    is_error: false,
                    image: output.image,
                })
            }
            Ok(Err(e)) => {
                self.close(entry, &decision, "failed", &e.message);
                Some(refusal(call, &e.message))
            }
            Err(_) => {
                self.close(entry, &decision, "failed", "It took too long.");
                Some(refusal(call, "The tool timed out."))
            }
        }
    }

    async fn ask(&mut self, action: &Action, risk: Risk, expected: &str) -> Answer {
        let leaves = risk == Risk::ReadOnly && self.input.destination != Destination::Local;
        let proposal = Proposal {
            id: new_id(),
            conversation_id: self.input.conversation_id.clone(),
            message_id: self.input.message_id.clone(),
            tool: action.tool,
            risk,
            title: action.title.clone(),
            resource: action.resource.clone(),
            details: action.details.clone(),
            reversible: true,
            undo_note: action.undo_note.into(),
            shared_with: leaves.then(|| {
                let place = if self.input.destination == Destination::Network { "on another computer" } else { "in the cloud" };
                format!("{} ({}), {place}", self.input.provider_name, self.input.request.model)
            }),
            after_reading: if risk >= Risk::Reversible {
                self.input.untrusted.iter().map(|l| clip(&reveal(l), 80).0).collect()
            } else {
                vec![]
            },
            fingerprint: expected.to_owned(),
            expires_at: now_ms() + APPROVAL_TTL.as_millis() as i64,
        };
        let id = proposal.id.clone();
        let started = Instant::now();
        let answer = self.s.approvals.open(proposal.clone());
        self.phase(Phase::WaitingForApproval);
        self.s.events.emit(UiEvent::ApprovalRequested { proposal });
        let answer = tokio::select! {
            biased;
            () = self.cancel.cancelled() => Answer::Stopped,
            decision = answer => match decision {
                Ok(Decision::Approve) => Answer::Approved,
                _ => Answer::Denied,
            },
            () = tokio::time::sleep(APPROVAL_TTL) => Answer::Expired,
        };
        self.waited += started.elapsed();
        self.s.approvals.discard(&id);
        self.s.events.emit(UiEvent::ApprovalResolved { id });
        answer
    }
}

enum Answer {
    Approved,
    Denied,
    Expired,
    Stopped,
}

/// A tool result that tells the model why nothing happened.
fn refusal(call: &ToolCall, why: &str) -> ToolResult {
    ToolResult { call_id: call.id.clone(), name: call.name.clone(), content: why.into(), is_error: true, image: None }
}
