//! Makes text safe to judge by eye.
//!
//! Some characters draw nothing or reorder the text around them. In a name or in text waiting for
//! approval they could hide what is really there, so they are shown as codes instead.

use crate::{CoreError, Result};

/// Joins emoji and some scripts, so it is only suspicious outside them.
const JOINERS: [char; 2] = ['\u{200C}', '\u{200D}'];

pub fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
        | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{2800}' | '\u{3164}'
        | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}' | '\u{E0000}'..='\u{E0FFF}')
}

/// Replaces invisible and control characters with a visible code. Line breaks and tabs stay.
pub fn reveal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut before = 'a';
    while let Some(c) = chars.next() {
        let joins =
            JOINERS.contains(&c) && !before.is_ascii() && chars.peek().is_some_and(|n| !n.is_ascii() && !is_invisible(*n));
        // One selector picks how the character before it is drawn. More than one draws nothing.
        let selects = matches!(c, '\u{FE00}'..='\u{FE0F}')
            && !is_invisible(before)
            && (!before.is_ascii() || (matches!(before, '0'..='9' | '#' | '*') && chars.peek() == Some(&'\u{20E3}')));
        if !joins && !selects && (is_invisible(c) || (c.is_control() && !matches!(c, '\n' | '\t'))) {
            out.push_str(&format!("[U+{:04X}]", c as u32));
        } else {
            out.push(c);
        }
        before = c;
    }
    out
}

/// Refuses control characters, which a terminal or another app could act on, and settles line
/// endings. What is approved is exactly what is used.
pub fn plain(text: &str, name: &str) -> Result<String> {
    let text = text.replace("\r\n", "\n");
    if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
        return Err(CoreError::invalid(format!("{name} contains control characters, which aren't allowed.")));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_and_reordering_characters_become_visible() {
        assert_eq!(reveal("a\u{202E}fdp.exe"), "a[U+202E]fdp.exe");
        assert_eq!(reveal("pay\u{200B}pal"), "pay[U+200B]pal");
        assert_eq!(reveal("x\u{200D}y"), "x[U+200D]y");
        assert_eq!(reveal("a\u{1b}[2J\0"), "a[U+001B][2J[U+0000]");
        assert_eq!(reveal("ok\u{FE01}"), "ok[U+FE01]");
        assert_eq!(reveal("☺\u{FE0F}\u{FE01}\u{FE02}"), "☺\u{FE0F}[U+FE01][U+FE02]");
    }

    #[test]
    fn ordinary_text_in_any_script_is_left_alone() {
        for t in ["one\n\ttwo", "👨‍👩‍👧 family", "می‌خواهم", "مرحبا", "café — naïve", "❤️ 1️⃣"]
        {
            assert_eq!(reveal(t), t);
        }
    }

    #[test]
    fn control_characters_are_refused_and_line_endings_settled() {
        assert_eq!(plain("a\r\nb\tc", "Text").unwrap(), "a\nb\tc");
        for bad in ["a\0", "a\u{1b}[0m", "safe\revil", "a\u{8}"] {
            assert!(plain(bad, "Text").is_err());
        }
    }
}
