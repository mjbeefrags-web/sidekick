use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use url::Url;

use super::{ToolName, search};
use crate::{
    CoreError, Result,
    context::{
        Image, clip,
        files::{FileKind, MAX_FILE_BYTES, decode_text, may_open, sniff},
        folders::{Resolved, resolve},
        visible::{plain, reveal},
    },
    permissions::approvals::Detail,
    persistence::{
        Store,
        library::{MAX_NOTE_CHARS, check_memory},
    },
    platform::Platform,
};

const READ_CHARS: usize = 16_000;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PathArgs {
    path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchArgs {
    query: String,
    #[serde(default)]
    in_contents: bool,
    #[serde(default)]
    folder: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadArgs {
    path: String,
    #[serde(default)]
    start_line: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UrlArgs {
    url: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextArgs {
    text: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteArgs {
    title: String,
    body: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MemoryArgs {
    content: String,
}

#[derive(Debug, Clone)]
enum Step {
    ActiveWindow,
    Capture,
    SystemStatus,
    ListRoots,
    List(Resolved),
    Search { roots: Vec<Resolved>, query: String, in_contents: bool },
    Read { file: Resolved, start_line: usize },
    OpenUrl(Url),
    OpenFile(Resolved),
    Copy(String),
    Note { title: String, body: String },
    Memory(String),
}

/// A validated tool call, ready to be shown, approved and run.
#[derive(Debug, Clone)]
pub struct Action {
    pub tool: ToolName,
    /// The tool whose policy also applies (see [`crate::permissions::decide`]).
    pub policy_tool: ToolName,
    /// Arguments after parsing: only known fields, in a fixed order.
    pub args: Value,
    pub title: String,
    pub resource: String,
    pub details: Vec<Detail>,
    pub undo_note: &'static str,
    /// True when the result contains content written by someone else.
    pub untrusted_result: bool,
    /// The real location behind `resource`, if it has one. Never shown; part of the fingerprint.
    pub location: String,
    step: Step,
}

pub struct ToolContext {
    pub store: Arc<Store>,
    pub platform: Arc<dyn Platform>,
    pub conversation_id: String,
    pub vision: bool,
}

#[derive(Debug)]
pub struct Output {
    /// Typed result, serialised for the model.
    pub value: Value,
    /// One line for the activity history. Never includes contents.
    pub summary: String,
    pub image: Option<Arc<Image>>,
}

fn parse<T: DeserializeOwned>(args: &Value) -> Result<T> {
    // Models sometimes send null or an empty string for "no arguments".
    let empty = json!({});
    let args = if args.is_null() || args.as_str() == Some("") { &empty } else { args };
    T::deserialize(args).map_err(|e| CoreError::invalid(format!("Invalid arguments: {}", clip(&e.to_string(), 200).0)))
}

fn required(text: &str, name: &str, max: usize) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(CoreError::invalid(format!("{name} is empty.")));
    }
    if text.chars().count() > max {
        return Err(CoreError::invalid(format!("{name} is longer than {max} characters.")));
    }
    plain(text, name)
}

/// Accepts ordinary web addresses only.
pub fn check_url(raw: &str) -> Result<Url> {
    let refuse = |m: &str| Err(CoreError::invalid(m));
    if raw.len() > 2000 || raw.chars().any(char::is_control) {
        return refuse("That web address isn't valid.");
    }
    let Ok(url) = Url::parse(raw.trim()) else { return refuse("That web address isn't valid.") };
    // Writing other alphabets as %XX makes an address longer than what the model sent.
    if url.as_str().len() > 2000 {
        return refuse("That web address is too long.");
    }
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) {
        return refuse("Sidekick only opens http and https addresses.");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return refuse("That address hides a user name before the site name, a common trick, so Sidekick won't open it.");
    }
    Ok(url)
}

impl Action {
    /// Parses and validates a call. Nothing happens yet. Called again right before running, so
    /// folder approvals and links are checked against their state at that moment.
    pub fn prepare(tool: ToolName, raw: &Value, store: &Store) -> Result<Self> {
        let detail = |label: &str, value: &str| Detail { label: label.into(), value: value.into() };
        let mut a = Action {
            tool,
            policy_tool: tool,
            args: json!({}),
            title: tool.spec().label.into(),
            resource: String::new(),
            details: vec![],
            undo_note: "Nothing is changed.",
            untrusted_result: false,
            location: String::new(),
            step: Step::ActiveWindow,
        };
        match tool {
            ToolName::GetActiveWindowMetadata => {
                parse::<NoArgs>(raw)?;
                a.title = "Read the active window's title".into();
                a.resource = "The window you were using".into();
                a.untrusted_result = true;
            }
            ToolName::CaptureScreenOrWindow => {
                parse::<NoArgs>(raw)?;
                a.title = "Capture a window or screen once".into();
                a.resource = "You choose what in the next step".into();
                a.untrusted_result = true;
                a.step = Step::Capture;
            }
            ToolName::GetSystemStatus => {
                parse::<NoArgs>(raw)?;
                a.title = "Check processor, memory and graphics use".into();
                a.resource = "This PC".into();
                a.step = Step::SystemStatus;
            }
            ToolName::ListApprovedFolder => {
                let args: PathArgs = parse(raw)?;
                let path = args.path.trim().trim_matches('/').to_owned();
                if path.is_empty() || path == "." {
                    a.title = "List approved folders".into();
                    a.resource = "Approved folders".into();
                    a.step = Step::ListRoots;
                } else {
                    let folder = resolve(&store.folders()?, &path)?;
                    a.title = "List a folder".into();
                    a.resource = folder.shown.clone();
                    a.untrusted_result = true;
                    a.step = Step::List(folder);
                }
                a.args = serde_json::to_value(PathArgs { path })?;
            }
            ToolName::SearchApprovedFiles => {
                let mut args: SearchArgs = parse(raw)?;
                args.query = required(&args.query, "The search", 200)?;
                args.folder = args.folder.filter(|f| !f.trim().is_empty());
                let folders = store.folders()?;
                if folders.is_empty() {
                    return Err(CoreError::denied(
                        "No folders are approved yet. The user can add one in Settings > Permissions.",
                    ));
                }
                let roots = match &args.folder {
                    Some(f) => vec![resolve(&folders, f)?],
                    None => folders.iter().filter_map(|f| resolve(&folders, &f.label).ok()).collect(),
                };
                a.resource = roots.iter().map(|r| r.shown.as_str()).collect::<Vec<_>>().join(", ");
                a.title = if args.in_contents { "Search inside files" } else { "Search file names" }.into();
                a.details.push(detail("Looking for", &args.query));
                if args.in_contents {
                    a.policy_tool = ToolName::ReadApprovedFile;
                }
                a.untrusted_result = true;
                a.step = Step::Search { roots, query: args.query.clone(), in_contents: args.in_contents };
                a.args = serde_json::to_value(args)?;
            }
            ToolName::ReadApprovedFile => {
                let args: ReadArgs = parse(raw)?;
                let file = resolve(&store.folders()?, &args.path)?;
                a.title = "Read a file".into();
                a.resource = file.shown.clone();
                a.untrusted_result = true;
                let start_line = args.start_line.unwrap_or(1).max(1) as usize;
                if start_line > 1 {
                    a.details.push(detail("From line", &start_line.to_string()));
                }
                a.step = Step::Read { file, start_line };
                a.args = serde_json::to_value(args)?;
            }
            ToolName::OpenUrl => {
                let args: UrlArgs = parse(raw)?;
                let url = check_url(&args.url)?;
                a.title = format!("Open {} in your browser", url.host_str().unwrap_or("a web page"));
                a.resource = url.as_str().into();
                if let Some(q) = url.query() {
                    // Data can be smuggled out in an address, so it is pointed out.
                    a.details.push(detail("Sends to that site", &clip(q, 1000).0));
                }
                a.undo_note = "You can close the page, but the site will have received the whole address above.";
                a.args = serde_json::to_value(UrlArgs { url: url.as_str().into() })?;
                a.step = Step::OpenUrl(url);
            }
            ToolName::OpenApprovedFile => {
                let args: PathArgs = parse(raw)?;
                let file = resolve(&store.folders()?, &args.path)?;
                if !file.real.is_file() || !may_open(&file.real) {
                    return Err(CoreError::denied(
                        "Sidekick only opens documents, pictures and media. It won't open programs, scripts, shortcuts or folders.",
                    ));
                }
                a.title = "Open a file in its usual app".into();
                a.resource = file.shown.clone();
                a.undo_note = "The file isn't changed. You can close it.";
                a.args = serde_json::to_value(args)?;
                a.step = Step::OpenFile(file);
            }
            ToolName::CopyToClipboard => {
                let mut args: TextArgs = parse(raw)?;
                args.text = plain(&args.text, "The text")?;
                if args.text.is_empty() || args.text.chars().count() > 20_000 {
                    return Err(CoreError::invalid("The text must be between 1 and 20000 characters."));
                }
                a.title = "Copy text to your clipboard".into();
                a.resource = "Clipboard".into();
                a.details.push(detail("Text", &args.text));
                a.undo_note = "This replaces what's on your clipboard now.";
                a.step = Step::Copy(args.text.clone());
                a.args = serde_json::to_value(args)?;
            }
            ToolName::CreateNote => {
                let args: NoteArgs = parse(raw)?;
                let title = required(&args.title, "The title", 200)?;
                let body = required(&args.body, "The note", MAX_NOTE_CHARS)?;
                a.title = "Save a note".into();
                a.resource = "Notes in Sidekick".into();
                a.details = vec![detail("Title", &title), detail("Note", &body)];
                a.undo_note = "You can delete the note in Memory.";
                a.args = serde_json::to_value(NoteArgs { title: title.clone(), body: body.clone() })?;
                a.step = Step::Note { title, body };
            }
            ToolName::SaveMemory => {
                let args: MemoryArgs = parse(raw)?;
                let content = plain(check_memory(&args.content)?, "The memory")?;
                a.title = "Remember this".into();
                a.resource = "Memory in Sidekick".into();
                a.details.push(detail("Memory", &content));
                a.undo_note = "You can edit or delete it in Memory. Until then it's included in new messages.";
                a.args = serde_json::to_value(MemoryArgs { content: content.clone() })?;
                a.step = Step::Memory(content);
            }
        }
        a.location = match &a.step {
            Step::List(r) | Step::Read { file: r, .. } | Step::OpenFile(r) => r.real.to_string_lossy().into_owned(),
            Step::Search { roots, .. } => roots.iter().map(|r| r.real.to_string_lossy()).collect::<Vec<_>>().join("|"),
            _ => String::new(),
        };
        // What the person sees must not hide anything. What runs is untouched, in `step`.
        a.title = reveal(&a.title);
        a.resource = reveal(&a.resource);
        for d in &mut a.details {
            d.value = reveal(&d.value);
        }
        Ok(a)
    }

    pub async fn run(&self, cx: &ToolContext) -> Result<Output> {
        let out = |value: Value, summary: String| Ok(Output { value, summary, image: None });
        match &self.step {
            Step::ActiveWindow => {
                let w = cx.platform.active_window()?;
                out(json!({ "app": w.app, "title": w.title }), format!("Read the title of a window in {}", w.app))
            }
            Step::Capture => {
                let captured = cx
                    .platform
                    .pick_and_capture()
                    .await?
                    .ok_or_else(|| CoreError::new("cancelled", "The user closed the picker without choosing anything."))?;
                let size = format!("{} × {}", captured.image.width, captured.image.height);
                let image = Arc::new(captured.image);
                if cx.vision {
                    let value = json!({ "captured": captured.label, "note": "The image is attached to this result." });
                    return Ok(Output { value, summary: format!("Captured {} ({size})", captured.label), image: Some(image) });
                }
                let summary = format!("Captured {} ({size}) and read its text on this PC", captured.label);
                out(json!({ "captured": captured.label, "text_read_from_image": clip(&captured.text, READ_CHARS).0 }), summary)
            }
            Step::SystemStatus => {
                let status = cx.platform.system_status().await?;
                out(serde_json::to_value(&status)?, "Read current system use".into())
            }
            Step::ListRoots => {
                let labels: Vec<String> = cx.store.folders()?.into_iter().map(|f| f.label).collect();
                let summary = format!("{} approved folder(s)", labels.len());
                out(json!({ "approved_folders": labels }), summary)
            }
            Step::List(folder) => {
                let folder = folder.clone();
                let found =
                    blocking(move |_| search::list(&folder)).await?.map_err(|_| CoreError::invalid("That isn't a folder."))?;
                let summary = format!("{} item(s)", found.results.len());
                out(serde_json::to_value(found)?, summary)
            }
            Step::Search { roots, query, in_contents } => {
                let (roots, query, in_contents) = (roots.clone(), query.clone(), *in_contents);
                let found = blocking(move |stop| search::search(&roots, &query, in_contents, stop)).await?;
                let summary = format!("{} match(es)", found.results.len());
                out(serde_json::to_value(found)?, summary)
            }
            Step::Read { file, start_line } => self.read(file, *start_line, cx).await,
            Step::OpenUrl(url) => {
                cx.platform.open_url(url)?;
                out(json!({ "opened": true }), "Opened in your browser".into())
            }
            Step::OpenFile(file) => {
                // While this handle is open the checked file can't be renamed, replaced or deleted.
                let _guard = file.guard()?;
                cx.platform.open_file(Path::new(&file.real))?;
                out(json!({ "opened": true }), "Opened in its usual app".into())
            }
            Step::Copy(text) => {
                cx.platform.write_clipboard(text)?;
                out(json!({ "copied": true }), format!("Copied {} characters", text.chars().count()))
            }
            Step::Note { title, body } => {
                cx.store.add_note(title, body)?;
                out(json!({ "saved": true }), "Note saved".into())
            }
            Step::Memory(content) => {
                cx.store.add_memory(content, Some(&cx.conversation_id))?;
                out(json!({ "saved": true }), "Saved to memory".into())
            }
        }
    }

    async fn read(&self, file: &Resolved, start_line: usize, cx: &ToolContext) -> Result<Output> {
        let target = file.clone();
        let bytes = blocking(move |_| target.read(MAX_FILE_BYTES)).await??;
        let (text, note) = match sniff(&bytes) {
            Some(FileKind::Text) => (decode_text(&bytes)?, None),
            Some(FileKind::Pdf) => {
                let pdf = cx.platform.pdf_text(bytes).await?;
                (
                    pdf.text,
                    Some(format!("Text recognised from {} of {} pages. It may contain small errors.", pdf.read, pdf.total)),
                )
            }
            Some(FileKind::Image(_)) => (cx.platform.image_text(bytes).await?, Some("Text recognised from an image.".to_owned())),
            None => return Err(CoreError::new("unsupported_file", "Sidekick can't read this type of file.")),
        };
        let total = text.lines().count();
        let mut part = String::new();
        let mut next = start_line;
        for line in text.lines().skip(start_line - 1) {
            if part.len() + line.len() > READ_CHARS && !part.is_empty() {
                break;
            }
            part.push_str(&clip(line, READ_CHARS).0);
            part.push('\n');
            next += 1;
        }
        let more = next <= total;
        let value = json!({
            "path": file.shown,
            "lines": format!("{start_line}-{} of {total}", next.saturating_sub(1)),
            "note": note,
            "continue_from_line": more.then_some(next),
            "untrusted_content": part,
        });
        Ok(Output { value, summary: format!("Read {} of {total} line(s)", next - start_line), image: None })
    }
}

struct StopOnDrop(Arc<AtomicBool>);
impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Runs disk work off the async threads. If the caller is cancelled, the work is told to stop.
async fn blocking<T: Send + 'static>(work: impl FnOnce(&AtomicBool) -> T + Send + 'static) -> Result<T> {
    let stop = Arc::new(AtomicBool::new(false));
    let _on_drop = StopOnDrop(stop.clone());
    tokio::task::spawn_blocking(move || work(&stop)).await.map_err(|_| CoreError::system("That operation stopped unexpectedly."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_web_addresses_are_accepted() {
        assert_eq!(check_url(" https://Example.com/a?b=c ").unwrap().as_str(), "https://example.com/a?b=c");
        for bad in [
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "ms-settings:privacy",
            "data:text/html,x",
            "https://google.com@evil.test/",
            "https://user:pw@evil.test/",
            "search-ms:query=x",
            r"\\server\share",
            "http://",
            "calc.exe",
            "",
            "https://a.test/\r\nX: y",
        ] {
            assert!(check_url(bad).is_err(), "{bad:?} should be refused");
        }
        assert!(check_url(&format!("https://evil.test/{}", "ы".repeat(900))).is_err(), "too long once written out");
    }

    #[test]
    fn unexpected_or_mistyped_arguments_are_refused() {
        let s = Store::in_memory().unwrap();
        for (tool, args) in [
            (ToolName::OpenUrl, json!({ "url": "https://a.test", "silent": true })),
            (ToolName::OpenUrl, json!({ "url": ["https://a.test"] })),
            (ToolName::OpenUrl, json!({})),
            (ToolName::GetSystemStatus, json!({ "command": "whoami" })),
            (ToolName::CreateNote, json!({ "title": "", "body": "x" })),
            (ToolName::CreateNote, json!({ "title": "x", "body": "x".repeat(MAX_NOTE_CHARS + 1) })),
            (ToolName::SaveMemory, json!("text")),
            (ToolName::SearchApprovedFiles, json!({ "query": "x" })), // no folders approved
            (ToolName::ReadApprovedFile, json!({ "path": "C:/Windows/win.ini" })),
        ] {
            assert!(Action::prepare(tool, &args, &s).is_err(), "{tool:?} {args}");
        }
    }

    #[test]
    fn the_approval_shows_what_an_address_would_send() {
        let s = Store::in_memory().unwrap();
        let a = Action::prepare(ToolName::OpenUrl, &json!({ "url": "https://a.test/?stolen=notes" }), &s).unwrap();
        assert_eq!(a.resource, "https://a.test/?stolen=notes");
        assert_eq!(a.details[0].value, "stolen=notes");
    }
}
