//! The application, without a user interface. The desktop shell calls these methods and nothing
//! else.

use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::{
    CoreError, Result,
    agent::{self, Live, RunInput, Services},
    ai::{ChatRequest, Destination, ModelInfo, Provider, anthropic::Claude, demo::Demo, ollama::Ollama},
    context::{
        ContextItem, ContextKind, ContextPreview, Image, MAX_ITEM_CHARS, Tray,
        assemble::{assemble, chars_for_tokens, system_prompt},
        clip,
        files::{FileKind, MAX_FILE_BYTES, decode_text, sniff},
        folders::{protected_locations, vet_folder},
    },
    events::{EventSink, UiEvent},
    permissions::{
        Mode, Policy, Risk,
        approvals::{Approvals, Decision, Proposal},
    },
    persistence::{
        Store,
        conversations::{Conversation, ConversationSummary, Message},
        library::{Folder, Memory},
    },
    platform::{Captured, Clipboard, Platform},
    secret::Secret,
    settings::{ProviderKind, Settings},
    tools::{ToolInfo, ToolName},
};

const MAX_MESSAGE_CHARS: usize = 100_000;
const CLAUDE_OUTPUT_TOKENS: u32 = 16_000;
const CLAUDE_CONTEXT_TOKENS: u32 = 200_000;
/// How many recent questions keep their images in memory, for regenerate.
const REMEMBERED_IMAGES: usize = 8;

/// Where the next message goes and what the model there can do.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub provider: ProviderKind,
    pub provider_name: String,
    pub ready: bool,
    /// Why it isn't ready, as an error code and a sentence.
    pub problem_code: Option<&'static str>,
    pub problem: Option<String>,
    pub model: Option<ModelInfo>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SendInput {
    pub conversation_id: Option<String>,
    pub text: String,
    pub mode: Mode,
    pub context_ids: Vec<String>,
    pub include_memory: bool,
    pub agreed: Agreed,
}

/// What the person saw and agreed to when they pressed Send. Checked against what would really
/// happen, so a change in between is never acted on silently.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agreed {
    /// Where the interface said the message would go.
    pub to: Option<SentTo>,
    /// Earlier messages may also go to a recipient that hasn't had them.
    pub share_history: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SentTo {
    pub provider: ProviderKind,
    pub model: String,
    pub destination: Destination,
}

type Resolved = (Arc<dyn Provider>, String, ModelInfo);

/// Names who receives a request. Two models at the same place are the same recipient.
fn recipient(settings: &Settings, destination: Destination) -> String {
    match (destination, settings.provider) {
        (Destination::Local, _) => "local".into(),
        (_, ProviderKind::Anthropic) => "anthropic".into(),
        _ => format!("{} {}", destination.as_str(), settings.ollama_url),
    }
}

struct ActiveRun {
    message_id: String,
    cancel: CancellationToken,
}

pub struct Engine {
    store: Arc<Store>,
    platform: Arc<dyn Platform>,
    approvals: Arc<Approvals>,
    events: Arc<dyn EventSink>,
    tray: Tray,
    live: Live,
    runs: Mutex<HashMap<String, ActiveRun>>,
    images: Mutex<VecDeque<(String, Vec<Arc<Image>>)>>,
    data_dir: PathBuf,
}

impl Engine {
    pub fn new(store: Store, platform: Arc<dyn Platform>, events: Arc<dyn EventSink>, data_dir: &Path) -> Arc<Self> {
        Arc::new(Self {
            store: Arc::new(store),
            platform,
            approvals: Arc::default(),
            events,
            tray: Tray::default(),
            live: Live::default(),
            runs: Mutex::default(),
            images: Mutex::default(),
            data_dir: data_dir.to_owned(),
        })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn emit(&self, event: UiEvent) {
        self.events.emit(event);
    }

    // Providers

    fn provider(&self, settings: &Settings) -> Result<(Arc<dyn Provider>, String)> {
        match settings.provider {
            ProviderKind::None => Err(CoreError::new(
                "no_provider",
                "Choose how Sidekick should think: a local model with Ollama, or Claude in the cloud.",
            )),
            ProviderKind::Ollama => Ok((Arc::new(Ollama::new(&settings.ollama_url)?), "Ollama".into())),
            ProviderKind::Anthropic => {
                let key = self
                    .platform
                    .load_key()?
                    .ok_or_else(|| CoreError::new("no_key", "Add your Anthropic API key in Settings > AI providers."))?;
                Ok((Arc::new(Claude::new(&key)?), "Claude".into()))
            }
            ProviderKind::Demo => Ok((Arc::new(Demo), "Demo".into())),
        }
    }

    async fn resolve(&self, settings: &Settings) -> Result<Resolved> {
        let (provider, name) = self.provider(settings)?;
        let model = match settings.provider {
            ProviderKind::Anthropic => ModelInfo {
                id: settings.anthropic_model.clone(),
                label: settings.anthropic_model.clone(),
                vision: true,
                tools: true,
                thinking: false,
                destination: Destination::Cloud,
                context: Some(CLAUDE_CONTEXT_TOKENS),
            },
            _ => {
                let models = provider.models().await?;
                let wanted = if settings.provider == ProviderKind::Demo { "demo" } else { &settings.ollama_model };
                if models.is_empty() {
                    return Err(CoreError::new(
                        "no_models",
                        "Ollama is running but has no models yet. Install one, for example: ollama pull qwen3:8b",
                    ));
                }
                if wanted.is_empty() {
                    return Err(CoreError::new("no_model_chosen", "Choose a model in Settings > Models."));
                }
                models.into_iter().find(|m| m.id == wanted).ok_or_else(|| {
                    CoreError::new(
                        "model_missing",
                        format!("Ollama no longer has \"{wanted}\". Choose another in Settings > Models."),
                    )
                })?
            }
        };
        if settings.provider == ProviderKind::Ollama
            && model.destination != Destination::Local
            && !settings.consented(&model.id, model.destination)
        {
            let place = if model.destination == Destination::Cloud { "Ollama's servers" } else { "another computer" };
            return Err(CoreError::new(
                "cloud_consent",
                format!(
                    "\"{}\" runs on {place}, so messages would leave this PC. Allow that in Settings > Models, or choose a local model.",
                    model.id
                ),
            ));
        }
        Ok((provider, name, model))
    }

    fn check_agreed(&self, agreed: &Agreed, settings: &Settings, model: &ModelInfo, messages: &[Message]) -> Result<()> {
        let real = SentTo { provider: settings.provider, model: model.id.clone(), destination: model.destination };
        if agreed.to.as_ref() != Some(&real) {
            self.emit(UiEvent::SettingsChanged);
            return Err(CoreError::new(
                "target_changed",
                format!("Where this goes has changed to {}. Check the line below the message box, then send again.", model.id),
            ));
        }
        let (questions, attachments) = Self::unshared(messages, &recipient(settings, model.destination));
        if model.destination == Destination::Local || agreed.share_history || questions == 0 {
            return Ok(());
        }
        let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        let attached = if attachments > 0 { format!(" and {}", count(attachments, "attachment")) } else { String::new() };
        Err(CoreError::new(
            "shares_history",
            format!(
                "{} hasn't had this part of the conversation yet. Going on sends it {}{attached} from before, with the replies.",
                model.id,
                count(questions, "message"),
            ),
        ))
    }

    /// Counts the questions and attachments that `recipient` hasn't been sent. Each reply was
    /// made from everything before it, so its recipient has had all of that.
    fn unshared(messages: &[Message], recipient: &str) -> (usize, usize) {
        let had = messages.iter().rposition(|m| m.sent_to.as_deref() == Some(recipient)).map_or(0, |i| i + 1);
        let rest = messages[had..].iter().filter(|m| m.role == "user");
        rest.fold((0, 0), |(q, a), m| (q + 1, a + m.context.len()))
    }

    pub async fn target(&self) -> Result<Target> {
        let settings = self.store.settings()?;
        let provider_name = match settings.provider {
            ProviderKind::None => "No model",
            ProviderKind::Ollama => "Ollama",
            ProviderKind::Anthropic => "Claude",
            ProviderKind::Demo => "Demo",
        };
        let base = Target {
            provider: settings.provider,
            provider_name: provider_name.into(),
            ready: false,
            problem_code: None,
            problem: None,
            model: None,
        };
        Ok(match self.resolve(&settings).await {
            Ok((_, _, model)) => Target { ready: true, model: Some(model), ..base },
            Err(e) => Target { problem_code: Some(e.code), problem: Some(e.message), ..base },
        })
    }

    /// Lists models, which also proves that the connection and key work. Costs nothing.
    pub async fn models(&self, kind: ProviderKind) -> Result<Vec<ModelInfo>> {
        let settings = Settings { provider: kind, ..self.store.settings()? };
        let mut models = self.provider(&settings)?.0.models().await?;
        models.sort_by_key(|m| m.destination != Destination::Local);
        Ok(models)
    }

    pub fn save_key(&self, key: &str) -> Result<()> {
        let key = key.trim();
        if key.len() < 20 || key.chars().any(|c| !c.is_ascii_graphic()) {
            return Err(CoreError::new("bad_key", "That doesn't look like an Anthropic API key. They start with sk-ant-."));
        }
        self.platform.save_key(&Secret::new(key))?;
        self.emit(UiEvent::SettingsChanged);
        Ok(())
    }

    pub fn delete_key(&self) -> Result<()> {
        self.platform.delete_key()?;
        self.emit(UiEvent::SettingsChanged);
        Ok(())
    }

    pub fn has_key(&self) -> bool {
        matches!(self.platform.load_key(), Ok(Some(_)))
    }

    // Settings and permissions

    pub fn settings(&self) -> Result<Settings> {
        self.store.settings()
    }

    pub fn save_settings(&self, settings: Settings) -> Result<Settings> {
        let settings = settings.validated()?;
        self.store.save_settings(&settings)?;
        self.emit(UiEvent::SettingsChanged);
        Ok(settings)
    }

    pub fn tools(&self) -> Result<Vec<ToolInfo>> {
        let settings = self.store.settings()?;
        Ok(ToolName::ALL
            .into_iter()
            .map(|name| {
                let spec = name.spec();
                ToolInfo {
                    name,
                    label: spec.label,
                    explanation: spec.explanation,
                    risk: spec.risk,
                    can_always_allow: spec.risk < Risk::Reversible,
                    policy: settings.policy(name),
                }
            })
            .collect())
    }

    pub fn set_policy(&self, tool: ToolName, policy: Policy) -> Result<()> {
        let mut settings = self.store.settings()?;
        settings.policies.insert(tool, policy);
        self.save_settings(settings).map(drop)
    }

    /// `path` comes from the system folder picker, never from the interface or a model.
    pub fn approve_folder(&self, path: &Path) -> Result<Folder> {
        let (path, name) = vet_folder(path, &protected_locations(&self.data_dir))?;
        let folder = self.store.add_folder(&path, &name)?;
        self.store.record_user_action("folder", "Approved a folder", &folder.label)?;
        self.emit(UiEvent::SettingsChanged);
        Ok(folder)
    }

    pub fn remove_folder(&self, id: &str) -> Result<()> {
        self.store.remove_folder(id)?;
        self.emit(UiEvent::SettingsChanged);
        Ok(())
    }

    // Context

    pub fn tray(&self) -> &Tray {
        &self.tray
    }

    fn attach(&self, item: ContextItem) -> Result<ContextPreview> {
        let preview = self.tray.add(item)?;
        self.emit(UiEvent::ContextChanged);
        Ok(preview)
    }

    pub fn detach(&self, id: &str) {
        self.tray.remove(id);
        self.emit(UiEvent::ContextChanged);
    }

    pub fn attach_text(&self, text: &str) -> Result<ContextPreview> {
        self.attach(ContextItem::text(ContextKind::Text, "Pasted text", "Text you pasted", text))
    }

    pub async fn attach_clipboard(&self) -> Result<ContextPreview> {
        match self.platform.read_clipboard()? {
            Clipboard::Text(text) => {
                self.attach(ContextItem::text(ContextKind::Clipboard, "Clipboard", "Text copied from your clipboard", &text))
            }
            Clipboard::Image(image) => {
                let text = self.platform.image_text(image.bytes.clone()).await.unwrap_or_default();
                self.attach(picture(ContextKind::Clipboard, "Clipboard picture".into(), image, &text))
            }
            Clipboard::Empty => Err(CoreError::invalid("Your clipboard has no text or picture.")),
        }
    }

    pub fn attach_active_window(&self) -> Result<ContextPreview> {
        let w = self.platform.active_window()?;
        let text = format!("App: {}\nWindow title: {}", w.app, w.title);
        self.attach(ContextItem::text(
            ContextKind::Window,
            format!("Window in {}", w.app),
            "App name and window title only",
            &text,
        ))
    }

    pub async fn attach_system_status(&self) -> Result<ContextPreview> {
        let status = self.platform.system_status().await?;
        let text = serde_json::to_string_pretty(&status)?;
        self.attach(ContextItem::text(
            ContextKind::System,
            "System status",
            "Processor, memory and graphics use a moment ago",
            &text,
        ))
    }

    pub async fn attach_window_capture(&self) -> Result<ContextPreview> {
        let c = self.platform.capture_active_window().await?;
        self.attach_capture(c)
    }

    pub async fn attach_picked_capture(&self) -> Result<Option<ContextPreview>> {
        match self.platform.pick_and_capture().await? {
            Some(c) => self.attach_capture(c).map(Some),
            None => Ok(None),
        }
    }

    fn attach_capture(&self, c: Captured) -> Result<ContextPreview> {
        self.attach(picture(ContextKind::Capture, c.label, c.image, &c.text))
    }

    /// `path` comes from the system file picker, so choosing the file is the permission.
    pub async fn attach_file(&self, path: &Path) -> Result<ContextPreview> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let too_big = || CoreError::invalid("That file is larger than 20 MB.");
        let size = tokio::fs::metadata(path).await.map_err(|_| CoreError::system("That file couldn't be opened."))?.len();
        if size > MAX_FILE_BYTES {
            return Err(too_big());
        }
        let bytes = tokio::fs::read(path).await.map_err(|_| CoreError::system("That file couldn't be read."))?;
        match sniff(&bytes) {
            Some(FileKind::Text) => self.attach(ContextItem::text(ContextKind::File, name, "Text file", &decode_text(&bytes)?)),
            Some(FileKind::Pdf) => {
                let pdf = self.platform.pdf_text(bytes).await?;
                let detail = format!("Text recognised on this PC from {} of {} pages", pdf.read, pdf.total);
                self.attach(ContextItem::text(ContextKind::File, name, detail, &pdf.text))
            }
            Some(FileKind::Image(media_type)) => {
                if bytes.len() > 5 * 1024 * 1024 {
                    return Err(CoreError::invalid("Pictures can be up to 5 MB."));
                }
                let text = self.platform.image_text(bytes.clone()).await.unwrap_or_default();
                self.attach(picture(ContextKind::File, name, Image { bytes, media_type, width: 0, height: 0 }, &text))
            }
            None => Err(CoreError::new(
                "unsupported_file",
                "Sidekick can read text files, PDFs, PNG and JPEG pictures. This isn't one of those.",
            )),
        }
    }

    // Conversations

    pub fn conversation(&self, id: &str) -> Result<Conversation> {
        let mut c = self.store.conversation(id)?;
        let live = self.live.lock().unwrap();
        for m in &mut c.messages {
            if let Some(text) = live.get(&m.id) {
                m.content = text.clone();
            }
        }
        Ok(c)
    }

    fn is_running(&self, conversation_id: &str) -> bool {
        self.runs.lock().unwrap().contains_key(conversation_id)
    }

    /// Stores the question and starts the reply. Fails before storing anything if the model
    /// can't be reached, so the text stays in the input box.
    pub async fn send(self: &Arc<Self>, input: SendInput) -> Result<ConversationSummary> {
        let text = input.text.trim();
        if input.mode == Mode::Remember {
            return Err(CoreError::invalid("Remember saves text directly."));
        }
        if text.is_empty() {
            return Err(CoreError::invalid("Type a message first."));
        }
        if text.chars().count() > MAX_MESSAGE_CHARS {
            return Err(CoreError::invalid("That message is too long. Attach the text as a file instead."));
        }
        if input.conversation_id.as_deref().is_some_and(|id| self.is_running(id)) {
            return Err(CoreError::new("busy", "Sidekick is still answering. Stop it first, or wait."));
        }
        let items = self.tray.get(&input.context_ids)?;
        let settings = self.store.settings()?;
        let target = self.resolve(&settings).await?;

        let conversation = match &input.conversation_id {
            Some(id) => {
                let c = self.store.conversation(id)?;
                self.check_agreed(&input.agreed, &settings, &target.2, &c.messages)?;
                c.summary
            }
            None => {
                self.check_agreed(&input.agreed, &settings, &target.2, &[])?;
                self.store.create_conversation(text, input.mode)?
            }
        };
        let sent: Vec<_> = items.iter().map(ContextItem::sent).collect();
        let question = self.store.add_user_message(&conversation.id, text, input.mode, input.include_memory, &sent)?;
        let images: Vec<_> = items.iter().filter_map(|i| i.image.clone()).collect();
        if !images.is_empty() {
            let mut kept = self.images.lock().unwrap();
            kept.push_back((question.id.clone(), images));
            while kept.len() > REMEMBERED_IMAGES {
                kept.pop_front();
            }
        }
        if let Err(e) = self.start(&conversation.id, input.mode, settings, target) {
            // Nothing was sent, so nothing is left behind either.
            self.undo_question(&conversation.id, &question, input.conversation_id.is_none());
            return Err(e);
        }
        self.tray.remove_all(&input.context_ids);
        self.emit(UiEvent::ContextChanged);
        self.emit(UiEvent::ConversationsChanged);
        Ok(conversation)
    }

    fn undo_question(&self, conversation_id: &str, question: &Message, was_new: bool) {
        let _ = if was_new { self.store.delete_conversation(conversation_id) } else { self.store.delete_message(&question.id) };
    }

    /// Answers the last question again: after an error, a stop, or for a different answer. Goes
    /// out with the same attachments and the same choice about memories.
    pub async fn regenerate(self: &Arc<Self>, conversation_id: &str, agreed: Agreed) -> Result<()> {
        if self.is_running(conversation_id) {
            return Err(CoreError::new("busy", "Sidekick is still answering. Stop it first, or wait."));
        }
        let settings = self.store.settings()?;
        let target = self.resolve(&settings).await?;
        self.check_agreed(&agreed, &settings, &target.2, &self.store.conversation(conversation_id)?.messages)?;
        let question = self.store.drop_replies_after_last_question(conversation_id)?;
        self.start(conversation_id, question.mode, settings, target)
    }

    fn start(
        self: &Arc<Self>,
        conversation_id: &str,
        mode: Mode,
        settings: Settings,
        (provider, provider_name, model): Resolved,
    ) -> Result<()> {
        let history = self.store.conversation(conversation_id)?.messages;
        let question = history.last().ok_or_else(|| CoreError::invalid("There is nothing to answer yet."))?;
        let images =
            self.images.lock().unwrap().iter().find(|(id, _)| *id == question.id).map(|(_, i)| i.clone()).unwrap_or_default();

        let context_tokens = match settings.provider {
            ProviderKind::Ollama => settings.ollama_context.min(model.context.unwrap_or(u32::MAX)),
            _ => CLAUDE_CONTEXT_TOKENS,
        };
        let max_output_tokens =
            if settings.provider == ProviderKind::Anthropic { CLAUDE_OUTPUT_TOKENS } else { context_tokens / 3 };
        let tools: Vec<_> = if model.tools {
            ToolName::ALL
                .into_iter()
                .filter(|t| t.spec().modes.contains(&mode) && settings.policy(*t) != Policy::Off)
                .map(ToolName::definition)
                .collect()
        } else {
            vec![]
        };
        let memories: Vec<Memory> = if question.include_memory && settings.use_memory { self.store.memories()? } else { vec![] };
        let system = system_prompt(mode, !tools.is_empty(), &memories);
        let overhead = system.len() + tools.iter().map(|t| t.description.len() + t.schema.to_string().len()).sum::<usize>();
        let budget_chars = chars_for_tokens(context_tokens - max_output_tokens).saturating_sub(overhead);
        let assembled = assemble(&history, images, model.vision, budget_chars)?;

        let sent_to = recipient(&settings, model.destination);
        let message =
            self.store.start_assistant_message(conversation_id, mode, &model.id, model.destination.as_str(), &sent_to)?;
        let cancel = CancellationToken::new();
        {
            let mut runs = self.runs.lock().unwrap();
            if runs.contains_key(conversation_id) {
                drop(runs);
                self.store.delete_message(&message.id)?;
                return Err(CoreError::new("busy", "Sidekick is still answering. Stop it first, or wait."));
            }
            runs.insert(conversation_id.to_owned(), ActiveRun { message_id: message.id.clone(), cancel: cancel.clone() });
        }
        self.live.lock().unwrap().insert(message.id.clone(), String::new());
        self.emit(UiEvent::RunStarted {
            conversation_id: conversation_id.to_owned(),
            message: message.clone(),
            dropped: assembled.dropped,
        });

        let input = RunInput {
            conversation_id: conversation_id.to_owned(),
            message_id: message.id,
            mode,
            provider,
            request: ChatRequest {
                think: model.thinking.then_some(settings.ollama_thinking),
                model: model.id,
                system,
                messages: assembled.messages,
                tools,
                max_output_tokens,
                context_tokens,
            },
            destination: model.destination,
            provider_name,
            vision: model.vision,
            budget_chars,
            untrusted: assembled.untrusted,
        };
        let engine = self.clone();
        tokio::spawn(async move {
            let services = Services {
                store: engine.store.clone(),
                platform: engine.platform.clone(),
                approvals: engine.approvals.clone(),
                events: engine.events.clone(),
                live: engine.live.clone(),
            };
            let conversation_id = input.conversation_id.clone();
            let message_id = input.message_id.clone();
            // Its own task, so that a bug in a run can't leave the conversation locked.
            let finished = tokio::spawn(async move { agent::run(&services, input, cancel).await }).await;
            engine.runs.lock().unwrap().remove(&conversation_id);
            if finished.is_err() {
                tracing::error!("a reply ended unexpectedly");
                engine.live.lock().unwrap().remove(&message_id);
                let failed = engine.store.finish_message(
                    &message_id,
                    "",
                    crate::persistence::conversations::Status::Failed,
                    Some(("internal", "Something went wrong inside Sidekick. Try again.")),
                );
                if let Ok(message) = failed {
                    engine.emit(UiEvent::RunFinished { conversation_id, message });
                }
            }
            engine.emit(UiEvent::ConversationsChanged);
        });
        Ok(())
    }

    pub fn stop(&self, conversation_id: &str) {
        if let Some(run) = self.runs.lock().unwrap().get(conversation_id) {
            run.cancel.cancel();
        }
    }

    pub fn stop_all(&self) {
        for run in self.runs.lock().unwrap().values() {
            run.cancel.cancel();
        }
    }

    /// Conversations that are being answered right now.
    pub fn running(&self) -> Vec<String> {
        self.runs.lock().unwrap().keys().cloned().collect()
    }

    pub fn running_message(&self, conversation_id: &str) -> Option<String> {
        self.runs.lock().unwrap().get(conversation_id).map(|r| r.message_id.clone())
    }

    pub fn delete_conversation(&self, id: &str) -> Result<()> {
        self.stop(id);
        self.store.delete_conversation(id)?;
        self.emit(UiEvent::ConversationsChanged);
        Ok(())
    }

    pub fn delete_all_conversations(&self) -> Result<()> {
        self.stop_all();
        self.images.lock().unwrap().clear();
        self.store.delete_all_conversations()?;
        self.emit(UiEvent::ConversationsChanged);
        self.emit(UiEvent::DataChanged);
        Ok(())
    }

    // Approvals

    pub fn approvals(&self) -> Vec<Proposal> {
        self.approvals.list()
    }

    pub fn respond(&self, id: &str, fingerprint: &str, decision: Decision) -> Result<()> {
        self.approvals.respond(id, fingerprint, decision)
    }

    // Memory

    /// Remember mode: saves exactly what the user typed. No model is involved.
    pub fn remember(&self, text: &str) -> Result<Memory> {
        let m = self.store.add_memory(text, None)?;
        self.store.record_user_action("memory", "Saved a memory", "Memory in Sidekick")?;
        self.emit(UiEvent::DataChanged);
        Ok(m)
    }

    /// Removes everything Sidekick has stored, including the API key. One failure doesn't stop
    /// the rest, and is reported at the end.
    pub fn erase_everything(&self) -> Result<()> {
        self.stop_all();
        self.tray.clear();
        self.images.lock().unwrap().clear();
        let done = [self.platform.delete_key(), self.store.erase()];
        for event in [UiEvent::ConversationsChanged, UiEvent::ContextChanged, UiEvent::DataChanged, UiEvent::SettingsChanged] {
            self.emit(event);
        }
        done.into_iter().collect()
    }
}

fn picture(kind: ContextKind, label: String, image: Image, text: &str) -> ContextItem {
    let detail =
        if text.trim().is_empty() { "Picture with no readable text" } else { "Picture, with its text recognised on this PC" };
    let (text, truncated) = clip(text, MAX_ITEM_CHARS);
    ContextItem { id: crate::new_id(), kind, label, detail: detail.into(), text, image: Some(Arc::new(image)), truncated }
}
