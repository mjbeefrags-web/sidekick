//! The tool registry.
//!
//! The set of tools is fixed at compile time. A model can only name one of them and supply
//! arguments, which are parsed into a typed [`Action`]; anything else is refused. Adding a tool
//! means adding a variant here, with its risk level, limits and preview.

mod actions;
mod search;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use actions::{Action, Output, ToolContext, check_url};

use crate::{
    ai::ToolDef,
    permissions::{Mode, Policy, Risk},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolName {
    GetActiveWindowMetadata,
    CaptureScreenOrWindow,
    GetSystemStatus,
    ListApprovedFolder,
    SearchApprovedFiles,
    ReadApprovedFile,
    OpenUrl,
    OpenApprovedFile,
    CopyToClipboard,
    CreateNote,
    SaveMemory,
}

pub struct ToolSpec {
    pub label: &'static str,
    /// Shown in Settings > Permissions.
    pub explanation: &'static str,
    /// Sent to the model.
    pub description: &'static str,
    pub risk: Risk,
    pub modes: &'static [Mode],
    pub default_policy: Policy,
    pub timeout_secs: u64,
    pub max_calls_per_run: u32,
    schema: fn() -> Value,
}

const READING: &[Mode] = &[Mode::Ask, Mode::Do];
const ACTING: &[Mode] = &[Mode::Do];

impl ToolSpec {
    /// Actions can be off or ask first. They can never be set to run without asking.
    pub fn clamp(&self, policy: Policy) -> Policy {
        if self.risk >= Risk::Reversible && policy == Policy::Allow { Policy::Ask } else { policy }
    }
}

impl ToolName {
    pub const ALL: [ToolName; 11] = [
        Self::GetActiveWindowMetadata,
        Self::CaptureScreenOrWindow,
        Self::GetSystemStatus,
        Self::ListApprovedFolder,
        Self::SearchApprovedFiles,
        Self::ReadApprovedFile,
        Self::OpenUrl,
        Self::OpenApprovedFile,
        Self::CopyToClipboard,
        Self::CreateNote,
        Self::SaveMemory,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::GetActiveWindowMetadata => "get_active_window_metadata",
            Self::CaptureScreenOrWindow => "capture_screen_or_window",
            Self::GetSystemStatus => "get_system_status",
            Self::ListApprovedFolder => "list_approved_folder",
            Self::SearchApprovedFiles => "search_approved_files",
            Self::ReadApprovedFile => "read_approved_file",
            Self::OpenUrl => "open_url",
            Self::OpenApprovedFile => "open_approved_file",
            Self::CopyToClipboard => "copy_to_clipboard",
            Self::CreateNote => "create_note",
            Self::SaveMemory => "save_memory",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == name)
    }

    pub fn spec(self) -> &'static ToolSpec {
        match self {
            Self::GetActiveWindowMetadata => &ToolSpec {
                label: "Active window",
                explanation: "The title and app name of the window you were using before you opened Sidekick.",
                description: "Get the title and app name of the window the user was using before opening Sidekick.",
                risk: Risk::ReadOnly,
                modes: READING,
                default_policy: Policy::Ask,
                timeout_secs: 5,
                max_calls_per_run: 2,
                schema: none,
            },
            Self::CaptureScreenOrWindow => &ToolSpec {
                label: "Screen capture",
                explanation: "One picture of a window or screen you pick in the Windows picker. Sidekick never captures on its own.",
                description: "Ask the user to pick a window or screen to capture once. Use only if seeing the screen is needed to answer.",
                risk: Risk::ReadOnly,
                modes: READING,
                default_policy: Policy::Ask,
                // Includes the time the user spends choosing in the system picker.
                timeout_secs: 120,
                max_calls_per_run: 2,
                schema: none,
            },
            Self::GetSystemStatus => &ToolSpec {
                label: "System status",
                explanation: "Current processor, memory and graphics use, and the busiest apps by name.",
                description: "Get current CPU, memory and GPU use and the busiest processes. Use for questions about performance or stuttering.",
                risk: Risk::ReadOnly,
                modes: READING,
                default_policy: Policy::Ask,
                timeout_secs: 10,
                max_calls_per_run: 3,
                schema: none,
            },
            Self::ListApprovedFolder => &ToolSpec {
                label: "List folders",
                explanation: "File and folder names inside folders you added. With a cloud model, the names leave this PC.",
                description: "List the contents of an approved folder. An empty path lists the approved folders themselves.",
                risk: Risk::ReadOnly,
                modes: READING,
                default_policy: Policy::Allow,
                timeout_secs: 10,
                max_calls_per_run: 12,
                schema: || {
                    object(json!({ "path": { "type": "string", "description": "Label/sub/folder, or empty" } }), &["path"])
                },
            },
            Self::SearchApprovedFiles => &ToolSpec {
                label: "Search files",
                explanation: "Finds files by name inside folders you added. Searching inside files follows the Read files setting.",
                description: "Find files in approved folders by name. Set in_contents to search the text inside files instead, which returns matching lines.",
                risk: Risk::ReadOnly,
                modes: READING,
                default_policy: Policy::Allow,
                timeout_secs: 20,
                max_calls_per_run: 8,
                schema: || {
                    object(
                        json!({
                            "query": { "type": "string", "description": "Words to look for. All must match." },
                            "in_contents": { "type": "boolean", "description": "Search inside files instead of file names" },
                            "folder": { "type": "string", "description": "Limit to this approved folder or a folder inside it" }
                        }),
                        &["query"],
                    )
                },
            },
            Self::ReadApprovedFile => &ToolSpec {
                label: "Read files",
                explanation: "The contents of files inside folders you approved. With a cloud model, the contents leave this PC.",
                description: "Read a text file or PDF from an approved folder. Long files are returned in parts: use start_line to continue.",
                risk: Risk::ReadOnly,
                modes: READING,
                default_policy: Policy::Ask,
                timeout_secs: 60,
                max_calls_per_run: 8,
                schema: || {
                    object(
                        json!({
                            "path": { "type": "string", "description": "Label/folder/file.txt" },
                            "start_line": { "type": "integer", "minimum": 1 }
                        }),
                        &["path"],
                    )
                },
            },
            Self::OpenUrl => &ToolSpec {
                label: "Open web pages",
                explanation: "Opens a web address in your default browser, after showing you the full address.",
                description: "Open a web page in the user's browser. Only http and https addresses.",
                risk: Risk::Reversible,
                modes: ACTING,
                default_policy: Policy::Ask,
                timeout_secs: 10,
                max_calls_per_run: 3,
                schema: || object(json!({ "url": { "type": "string" } }), &["url"]),
            },
            Self::OpenApprovedFile => &ToolSpec {
                label: "Open files",
                explanation: "Opens a document, picture or media file from an approved folder in its usual app. Programs and scripts are refused.",
                description: "Open a document, image or media file from an approved folder in its default app.",
                risk: Risk::Reversible,
                modes: ACTING,
                default_policy: Policy::Ask,
                timeout_secs: 10,
                max_calls_per_run: 3,
                schema: || object(json!({ "path": { "type": "string", "description": "Label/folder/file.pdf" } }), &["path"]),
            },
            Self::CopyToClipboard => &ToolSpec {
                label: "Copy to clipboard",
                explanation: "Replaces what's on your clipboard with text you've checked.",
                description: "Put text on the user's clipboard.",
                risk: Risk::Reversible,
                modes: ACTING,
                default_policy: Policy::Ask,
                timeout_secs: 5,
                max_calls_per_run: 3,
                schema: || object(json!({ "text": { "type": "string" } }), &["text"]),
            },
            Self::CreateNote => &ToolSpec {
                label: "Create notes",
                explanation: "Saves a note in Sidekick. You can delete it at any time.",
                description: "Save a note in Sidekick for the user.",
                risk: Risk::Reversible,
                modes: ACTING,
                default_policy: Policy::Ask,
                timeout_secs: 5,
                max_calls_per_run: 5,
                schema: || {
                    object(
                        json!({ "title": { "type": "string" }, "body": { "type": "string", "description": "Markdown" } }),
                        &["title", "body"],
                    )
                },
            },
            Self::SaveMemory => &ToolSpec {
                label: "Save to memory",
                explanation: "Adds something to what Sidekick remembers between conversations.",
                description: "Remember a fact for future conversations. Use only when the user asks you to remember something.",
                risk: Risk::Reversible,
                modes: ACTING,
                default_policy: Policy::Ask,
                timeout_secs: 5,
                max_calls_per_run: 3,
                schema: || {
                    object(json!({ "content": { "type": "string", "description": "One self-contained sentence" } }), &["content"])
                },
            },
        }
    }

    pub fn definition(self) -> ToolDef {
        let spec = self.spec();
        ToolDef { name: self.as_str(), description: spec.description, schema: (spec.schema)() }
    }
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn none() -> Value {
    object(json!({}), &[])
}

/// The registry as the settings screen shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: ToolName,
    pub label: &'static str,
    pub explanation: &'static str,
    pub risk: Risk,
    pub can_always_allow: bool,
    pub policy: Policy,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_unknown_names_are_refused() {
        for t in ToolName::ALL {
            assert_eq!(ToolName::parse(t.as_str()), Some(t));
            assert_eq!(serde_json::to_value(t).unwrap(), t.as_str());
        }
        for bad in ["run_powershell", "Open_Url", "open_url ", "", "delete_file"] {
            assert_eq!(ToolName::parse(bad), None);
        }
    }

    #[test]
    fn every_schema_is_closed_and_every_tool_is_limited() {
        for t in ToolName::ALL {
            let schema = t.definition().schema;
            assert_eq!(schema["additionalProperties"], false, "{t:?}");
            assert!(t.spec().risk < Risk::Sensitive, "{t:?} must not ship");
            assert!(t.spec().max_calls_per_run > 0 && t.spec().timeout_secs <= 120);
        }
    }
}
