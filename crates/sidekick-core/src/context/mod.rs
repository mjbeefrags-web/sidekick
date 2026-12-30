//! Context the user attached to the next message.
//!
//! Items are created only by an explicit user action and live here, not in the interface. The
//! interface shows a preview and refers to items by id, so what is previewed is what is sent.

pub mod assemble;
pub mod files;
pub mod folders;
pub mod visible;

use std::sync::{Arc, Mutex};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

use crate::{CoreError, Result, new_id, persistence::conversations::SentContext};

pub const MAX_ITEMS: usize = 10;
pub const MAX_ITEM_CHARS: usize = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContextKind {
    #[default]
    Text,
    Clipboard,
    Capture,
    Window,
    File,
    System,
}

#[derive(Clone)]
pub struct Image {
    pub bytes: Vec<u8>,
    pub media_type: &'static str,
    pub width: u32,
    pub height: u32,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({}x{}, {} bytes)", self.width, self.height, self.bytes.len())
    }
}

impl Image {
    pub fn base64(&self) -> String {
        STANDARD.encode(&self.bytes)
    }
}

#[derive(Debug, Clone)]
pub struct ContextItem {
    pub id: String,
    pub kind: ContextKind,
    pub label: String,
    /// One line describing where it came from and anything left out.
    pub detail: String,
    pub text: String,
    pub image: Option<Arc<Image>>,
    pub truncated: bool,
}

impl ContextItem {
    pub fn text(kind: ContextKind, label: impl Into<String>, detail: impl Into<String>, text: &str) -> Self {
        let (text, truncated) = clip(text, MAX_ITEM_CHARS);
        Self { id: new_id(), kind, label: label.into(), detail: detail.into(), text, image: None, truncated }
    }

    pub fn sent(&self) -> SentContext {
        SentContext {
            id: self.id.clone(),
            kind: self.kind,
            label: self.label.clone(),
            detail: self.detail.clone(),
            text: self.text.clone(),
            had_image: self.image.is_some(),
        }
    }
}

/// Cuts text at a character boundary. Returns whether anything was removed.
pub fn clip(text: &str, max_chars: usize) -> (String, bool) {
    match text.char_indices().nth(max_chars) {
        Some((at, _)) => (text[..at].to_owned(), true),
        None => (text.to_owned(), false),
    }
}

/// What the interface shows for an attached item.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPreview {
    pub id: String,
    pub kind: ContextKind,
    pub label: String,
    pub detail: String,
    pub chars: usize,
    pub has_image: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextContents {
    #[serde(flatten)]
    pub preview: ContextPreview,
    pub text: String,
    pub image: Option<String>,
}

impl From<&ContextItem> for ContextPreview {
    fn from(i: &ContextItem) -> Self {
        Self {
            id: i.id.clone(),
            kind: i.kind,
            label: i.label.clone(),
            detail: i.detail.clone(),
            chars: i.text.chars().count(),
            has_image: i.image.is_some(),
            truncated: i.truncated,
        }
    }
}

#[derive(Default)]
pub struct Tray {
    items: Mutex<Vec<ContextItem>>,
}

impl Tray {
    pub fn add(&self, item: ContextItem) -> Result<ContextPreview> {
        let mut items = self.items.lock().unwrap();
        if items.len() >= MAX_ITEMS {
            return Err(CoreError::invalid(format!("You can attach up to {MAX_ITEMS} items. Remove one first.")));
        }
        if item.text.trim().is_empty() && item.image.is_none() {
            return Err(CoreError::invalid("There was nothing to attach."));
        }
        let preview = ContextPreview::from(&item);
        items.push(item);
        Ok(preview)
    }

    pub fn list(&self) -> Vec<ContextPreview> {
        self.items.lock().unwrap().iter().map(ContextPreview::from).collect()
    }

    pub fn contents(&self, id: &str) -> Result<ContextContents> {
        let items = self.items.lock().unwrap();
        let i = items.iter().find(|i| i.id == id).ok_or_else(|| CoreError::not_found("That attachment"))?;
        Ok(ContextContents {
            preview: i.into(),
            text: i.text.clone(),
            image: i.image.as_ref().map(|img| format!("data:{};base64,{}", img.media_type, img.base64())),
        })
    }

    pub fn remove(&self, id: &str) {
        self.items.lock().unwrap().retain(|i| i.id != id);
    }

    pub fn clear(&self) {
        self.items.lock().unwrap().clear();
    }

    /// Looks up exactly the items the user saw when sending. Fails if one has gone, rather than
    /// sending something different from what was on screen.
    pub fn get(&self, ids: &[String]) -> Result<Vec<ContextItem>> {
        let items = self.items.lock().unwrap();
        ids.iter()
            .map(|id| items.iter().find(|i| &i.id == id).cloned().ok_or_else(|| CoreError::not_found("An attachment")))
            .collect()
    }

    pub fn remove_all(&self, ids: &[String]) {
        self.items.lock().unwrap().retain(|i| !ids.contains(&i.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_items_cannot_be_sent() {
        let t = Tray::default();
        let a = t.add(ContextItem::text(ContextKind::Text, "a", "", "hello")).unwrap();
        let b = t.add(ContextItem::text(ContextKind::Text, "b", "", "world")).unwrap();
        t.remove(&a.id);
        assert!(t.get(&[a.id, b.id.clone()]).is_err());
        assert_eq!(t.get(&[b.id]).unwrap().len(), 1);
    }

    #[test]
    fn clipping_respects_character_boundaries() {
        assert_eq!(clip("héllo", 2), ("hé".into(), true));
        assert_eq!(clip("مرحبا", 10), ("مرحبا".into(), false));
    }

    #[test]
    fn empty_items_and_overflow_are_refused() {
        let t = Tray::default();
        assert!(t.add(ContextItem::text(ContextKind::Text, "a", "", "  \n")).is_err());
        for _ in 0..MAX_ITEMS {
            t.add(ContextItem::text(ContextKind::Text, "a", "", "x")).unwrap();
        }
        assert!(t.add(ContextItem::text(ContextKind::Text, "a", "", "x")).is_err());
    }
}
