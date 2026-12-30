//! Approvals bound to one exact operation.
//!
//! The proposal is built and kept here. The interface only sends back an id, the fingerprint it
//! displayed and a decision; it can't supply or alter arguments. An approval is used once and
//! expires.

use std::{collections::HashMap, sync::Mutex, time::Duration};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::oneshot;

use super::Risk;
use crate::{CoreError, Result, tools::ToolName};

pub const APPROVAL_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Serialize)]
pub struct Detail {
    pub label: String,
    pub value: String,
}

/// Everything the approval card shows. It is derived from validated arguments, never from text
/// the model wrote about its own intentions.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String,
    pub conversation_id: String,
    pub message_id: String,
    pub tool: ToolName,
    pub risk: Risk,
    pub title: String,
    pub resource: String,
    pub details: Vec<Detail>,
    pub reversible: bool,
    pub undo_note: String,
    /// Where the result goes, for example "Claude (cloud)".
    pub shared_with: Option<String>,
    /// Untrusted sources the model had read before proposing this.
    pub after_reading: Vec<String>,
    pub fingerprint: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Approve,
    Deny,
}

/// Identifies one operation: the tool, its canonical arguments, the resource they resolved to, where
/// that really is, and the run that asked.
pub fn fingerprint(run_id: &str, tool: ToolName, args: &serde_json::Value, resource: &str, location: &str) -> String {
    let mut h = Sha256::new();
    for part in [run_id, tool.as_str(), &args.to_string(), resource, location] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Default)]
pub struct Approvals {
    pending: Mutex<HashMap<String, (Proposal, oneshot::Sender<Decision>)>>,
}

impl Approvals {
    pub fn open(&self, proposal: Proposal) -> oneshot::Receiver<Decision> {
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(proposal.id.clone(), (proposal, tx));
        rx
    }

    pub fn respond(&self, id: &str, fingerprint: &str, decision: Decision) -> Result<()> {
        let mut pending = self.pending.lock().unwrap();
        let Some((proposal, _)) = pending.get(id) else {
            return Err(CoreError::new("approval_expired", "That request has expired or was already answered."));
        };
        if proposal.fingerprint != fingerprint {
            return Err(CoreError::denied("The approval didn't match the operation on screen, so nothing was run."));
        }
        if proposal.expires_at < crate::now_ms() {
            pending.remove(id);
            return Err(CoreError::new("approval_expired", "That request has expired."));
        }
        let (_, tx) = pending.remove(id).expect("checked above");
        let _ = tx.send(decision);
        Ok(())
    }

    pub fn discard(&self, id: &str) {
        self.pending.lock().unwrap().remove(id);
    }

    pub fn list(&self) -> Vec<Proposal> {
        let mut all: Vec<_> = self.pending.lock().unwrap().values().map(|(p, _)| p.clone()).collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn proposal(id: &str, expires_at: i64) -> Proposal {
        Proposal {
            id: id.into(),
            conversation_id: "c".into(),
            message_id: "m".into(),
            tool: ToolName::OpenUrl,
            risk: Risk::Reversible,
            title: "Open".into(),
            resource: "https://example.com/".into(),
            details: vec![],
            reversible: true,
            undo_note: String::new(),
            shared_with: None,
            after_reading: vec![],
            fingerprint: fingerprint("r", ToolName::OpenUrl, &json!({"url": "https://example.com/"}), "https://example.com/", ""),
            expires_at,
        }
    }

    #[tokio::test]
    async fn an_approval_works_once_and_only_with_the_matching_fingerprint() {
        let a = Approvals::default();
        let p = proposal("1", crate::now_ms() + 10_000);
        let rx = a.open(p.clone());
        assert!(a.respond("1", "something-else", Decision::Approve).is_err());
        a.respond("1", &p.fingerprint, Decision::Approve).unwrap();
        assert_eq!(rx.await.unwrap(), Decision::Approve);
        assert!(a.respond("1", &p.fingerprint, Decision::Approve).is_err(), "must not be reusable");
    }

    #[test]
    fn an_expired_approval_is_refused() {
        let a = Approvals::default();
        let p = proposal("1", crate::now_ms() - 1);
        let _rx = a.open(p.clone());
        assert_eq!(a.respond("1", &p.fingerprint, Decision::Approve).unwrap_err().code, "approval_expired");
    }

    #[test]
    fn fingerprint_changes_with_any_part_of_the_operation() {
        let base = fingerprint("r", ToolName::OpenUrl, &json!({"url": "https://a.test/"}), "a", "");
        assert_ne!(base, fingerprint("r2", ToolName::OpenUrl, &json!({"url": "https://a.test/"}), "a", ""));
        assert_ne!(base, fingerprint("r", ToolName::CopyToClipboard, &json!({"url": "https://a.test/"}), "a", ""));
        assert_ne!(base, fingerprint("r", ToolName::OpenUrl, &json!({"url": "https://b.test/"}), "a", ""));
        assert_ne!(base, fingerprint("r", ToolName::OpenUrl, &json!({"url": "https://a.test/"}), "b", ""));
        assert_ne!(base, fingerprint("r", ToolName::OpenUrl, &json!({"url": "https://a.test/"}), "a", "elsewhere"));
    }
}
