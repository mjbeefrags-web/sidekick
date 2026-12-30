//! The authorization rules. They run in this process, outside the model, and take their input
//! only from the tool registry (compiled in) and the user's settings. Nothing a model writes can
//! change either.

pub mod approvals;

use serde::{Deserialize, Serialize};

use crate::{settings::Settings, tools::ToolName};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    /// Level 0: no external access.
    None,
    /// Level 1: reads data or context the user made available.
    ReadOnly,
    /// Level 2: a reversible action. Always previewed and confirmed.
    Reversible,
    /// Level 3: sensitive or irreversible. Not available in this release.
    Sensitive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    Off,
    Ask,
    Allow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Ask,
    Do,
    Remember,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Blocked(&'static str),
    NeedsApproval,
    Allowed,
}

/// Decides whether a tool call may proceed. Called when a call is proposed and again
/// immediately before it executes.
///
/// `policy_tool` can differ from `tool`: a content search is governed by the policy for reading
/// files, because its result contains file contents.
pub fn decide(mode: Mode, tool: ToolName, policy_tool: ToolName, settings: &Settings) -> Verdict {
    let spec = tool.spec();
    if spec.risk >= Risk::Sensitive {
        return Verdict::Blocked("Sensitive actions aren't available in this version of Sidekick.");
    }
    if !spec.modes.contains(&mode) {
        return Verdict::Blocked("This action isn't available in the current mode. Switch to Do to let Sidekick act.");
    }
    if settings.policy(tool) == Policy::Off || settings.policy(policy_tool) == Policy::Off {
        return Verdict::Blocked("This is turned off in Settings > Permissions.");
    }
    if spec.risk >= Risk::Reversible {
        return Verdict::NeedsApproval;
    }
    match (settings.policy(tool), settings.policy(policy_tool)) {
        (Policy::Allow, Policy::Allow) => Verdict::Allowed,
        _ => Verdict::NeedsApproval,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_mode_blocks_every_action_tool() {
        let s = Settings::default();
        for tool in ToolName::ALL {
            if tool.spec().risk >= Risk::Reversible {
                assert!(matches!(decide(Mode::Ask, tool, tool, &s), Verdict::Blocked(_)), "{tool:?}");
            }
        }
    }

    #[test]
    fn action_tools_need_approval_even_if_settings_say_allow() {
        let mut s = Settings::default();
        for tool in ToolName::ALL {
            s.policies.insert(tool, Policy::Allow);
        }
        for tool in ToolName::ALL {
            if tool.spec().risk == Risk::Reversible {
                assert_eq!(decide(Mode::Do, tool, tool, &s), Verdict::NeedsApproval, "{tool:?}");
            }
        }
    }

    #[test]
    fn off_wins_over_everything() {
        let mut s = Settings::default();
        s.policies.insert(ToolName::SearchApprovedFiles, Policy::Off);
        assert!(matches!(
            decide(Mode::Do, ToolName::SearchApprovedFiles, ToolName::SearchApprovedFiles, &s),
            Verdict::Blocked(_)
        ));
    }

    #[test]
    fn content_search_inherits_the_stricter_reading_policy() {
        let s = Settings::default();
        assert_eq!(decide(Mode::Ask, ToolName::SearchApprovedFiles, ToolName::SearchApprovedFiles, &s), Verdict::Allowed);
        assert_eq!(decide(Mode::Ask, ToolName::SearchApprovedFiles, ToolName::ReadApprovedFile, &s), Verdict::NeedsApproval);
    }

    #[test]
    fn remember_mode_exposes_no_tools() {
        for tool in ToolName::ALL {
            assert!(!tool.spec().modes.contains(&Mode::Remember));
        }
    }
}
