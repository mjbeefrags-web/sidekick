use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::{CoreError, Result, ai::Destination, permissions::Policy, tools::ToolName};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    #[default]
    None,
    Ollama,
    Anthropic,
    /// Scripted replies for exploring the interface and for automated tests. Never an AI.
    Demo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub onboarded: bool,
    pub provider: ProviderKind,
    pub ollama_url: String,
    pub ollama_model: String,
    /// Context window requested from Ollama. Its own default (often 4k) silently drops attachments.
    pub ollama_context: u32,
    pub ollama_thinking: bool,
    pub anthropic_model: String,
    pub shortcut: String,
    pub theme: Theme,
    pub reduce_motion: bool,
    pub launch_at_login: bool,
    pub use_memory: bool,
    /// Asks GitHub now and then whether a newer version was published.
    pub check_for_updates: bool,
    /// Models reached through Ollama that the user agreed may receive data although they don't run
    /// on this PC. Each entry is for one address and one place, so a change of either asks again.
    pub ollama_consent: Vec<Consent>,
    pub policies: BTreeMap<ToolName, Policy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Consent {
    pub url: String,
    pub model: String,
    pub destination: Destination,
}

pub const DEFAULT_SHORTCUT: &str = "Alt+Shift+Space";
pub const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";
pub const DEFAULT_ANTHROPIC_MODEL: &str = "claude-opus-5-6";

impl Default for Settings {
    fn default() -> Self {
        Self {
            onboarded: false,
            provider: ProviderKind::None,
            ollama_url: DEFAULT_OLLAMA_URL.into(),
            ollama_model: String::new(),
            ollama_context: 8192,
            ollama_thinking: false,
            anthropic_model: DEFAULT_ANTHROPIC_MODEL.into(),
            shortcut: DEFAULT_SHORTCUT.into(),
            theme: Theme::System,
            reduce_motion: false,
            launch_at_login: false,
            use_memory: true,
            check_for_updates: true,
            ollama_consent: vec![],
            policies: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// For when saved settings can't be read: nothing is allowed without asking.
    pub fn cautious() -> Self {
        Self { policies: ToolName::ALL.into_iter().map(|t| (t, Policy::Ask)).collect(), ..Self::default() }
    }

    pub fn consented(&self, model: &str, destination: Destination) -> bool {
        self.ollama_consent.iter().any(|c| c.url == self.ollama_url && c.model == model && c.destination == destination)
    }

    pub fn policy(&self, tool: ToolName) -> Policy {
        let chosen = self.policies.get(&tool).copied().unwrap_or(tool.spec().default_policy);
        tool.spec().clamp(chosen)
    }

    /// Checks user input and forces policies into the range their risk level permits.
    pub fn validated(mut self) -> Result<Self> {
        self.ollama_url = normalise_ollama_url(&self.ollama_url)?;
        self.ollama_context = self.ollama_context.clamp(2048, 131_072);
        self.ollama_model = clean_model_name(&self.ollama_model)?;
        self.anthropic_model = clean_model_name(&self.anthropic_model)?;
        if self.anthropic_model.is_empty() {
            self.anthropic_model = DEFAULT_ANTHROPIC_MODEL.into();
        }
        self.ollama_consent.dedup();
        if self.ollama_consent.len() > 200 {
            return Err(CoreError::invalid("Too many models are allowed. Withdraw them in Settings > Models first."));
        }
        if self.shortcut.len() > 64 {
            return Err(CoreError::invalid("That shortcut is too long."));
        }
        for (tool, policy) in self.policies.iter_mut() {
            *policy = tool.spec().clamp(*policy);
        }
        Ok(self)
    }
}

fn clean_model_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.len() > 200 || name.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(CoreError::invalid("That model name isn't valid."));
    }
    Ok(name.to_owned())
}

/// Accepts `http(s)://host[:port]` only, so the address can't smuggle credentials or a path.
pub fn normalise_ollama_url(raw: &str) -> Result<String> {
    let bad = || CoreError::invalid("Enter the Ollama address as http://host:port, for example http://127.0.0.1:11434.");
    let url = Url::parse(raw.trim()).map_err(|_| bad())?;
    let plain = matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && matches!(url.path(), "" | "/");
    if !plain {
        return Err(bad());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// Whether the address is this computer. Anything else is shown and treated as leaving the device.
pub fn is_loopback(raw: &str) -> bool {
    match Url::parse(raw).ok().and_then(|u| u.host().map(|h| h.to_owned())) {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_address_rejects_credentials_paths_and_other_schemes() {
        assert_eq!(normalise_ollama_url(" http://localhost:11434/ ").unwrap(), "http://localhost:11434");
        for bad in ["", "ftp://x", "http://a:b@host", "http://host/api", "http://host?x=1", "file:///c:/x", "localhost:11434"] {
            assert!(normalise_ollama_url(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn loopback_detection_is_not_fooled_by_lookalike_hosts() {
        assert!(is_loopback("http://127.0.0.1:11434"));
        assert!(is_loopback("http://[::1]:11434"));
        assert!(is_loopback("http://localhost:11434"));
        assert!(!is_loopback("http://127.0.0.1.example.com:11434"));
        assert!(!is_loopback("http://localhost.example.com"));
        assert!(!is_loopback("http://192.168.1.4:11434"));
    }

    #[test]
    fn action_tools_can_never_be_set_to_always_allow() {
        let mut s = Settings::default();
        s.policies.insert(ToolName::OpenUrl, Policy::Allow);
        assert_eq!(s.policy(ToolName::OpenUrl), Policy::Ask);
        assert_eq!(s.validated().unwrap().policies[&ToolName::OpenUrl], Policy::Ask);
    }
}
