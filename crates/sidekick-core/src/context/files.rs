//! Turning files into text.

use std::path::Path;

use crate::{CoreError, Result};

pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum FileKind {
    Text,
    Image(&'static str),
    Pdf,
}

/// Classifies by content first: extensions lie.
pub fn sniff(bytes: &[u8]) -> Option<FileKind> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some(FileKind::Image("image/png")),
        [0xFF, 0xD8, 0xFF, ..] => Some(FileKind::Image("image/jpeg")),
        [b'%', b'P', b'D', b'F', ..] => Some(FileKind::Pdf),
        _ if decode_text(bytes).is_ok() => Some(FileKind::Text),
        _ => None,
    }
}

/// Decodes UTF-8, UTF-16 with a byte order mark, or (as a last resort) Windows-1252.
pub fn decode_text(bytes: &[u8]) -> Result<String> {
    let binary = || CoreError::new("unsupported_file", "That isn't a text file Sidekick can read.");
    let text = match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => {
            let head = &bytes[..bytes.len().min(8192)];
            let control = head.iter().filter(|b| **b < 9 || (14..32).contains(*b)).count();
            if head.contains(&0) || control * 50 > head.len() {
                return Err(binary());
            }
            match std::str::from_utf8(bytes) {
                Ok(s) => s.to_owned(),
                // The read limit can cut the last character in half.
                Err(e) if e.valid_up_to() + 4 > bytes.len() => String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned(),
                Err(_) => bytes.iter().map(|b| *b as char).collect(),
            }
        }
    };
    Ok(text.replace("\r\n", "\n"))
}

fn utf16(bytes: &[u8], read: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| read(*c)).collect();
    String::from_utf16_lossy(&units)
}

/// File types Sidekick may open in their default app. A list of what is allowed, because the list
/// of file types that can run code on Windows is long and changes.
const OPENABLE: &[&str] = &[
    "txt", "md", "log", "pdf", "rtf", "docx", "xlsx", "pptx", "odt", "ods", "odp", "png", "jpg", "jpeg", "gif", "webp", "bmp",
    "heic", "mp3", "wav", "flac", "m4a", "mp4", "mkv", "mov", "webm", "avi", "epub",
];

pub fn may_open(path: &Path) -> bool {
    path.extension().is_some_and(|e| OPENABLE.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_common_encodings() {
        assert_eq!(decode_text("a\r\nمرحبا".as_bytes()).unwrap(), "a\nمرحبا");
        assert_eq!(decode_text(&[0xFF, 0xFE, b'h', 0, b'i', 0]).unwrap(), "hi");
        assert_eq!(decode_text(&[b'c', b'a', b'f', 0xE9, b' ', b'x', b'x', b'x', b'x']).unwrap(), "café xxxx");
        assert_eq!(decode_text(b"").unwrap(), "");
    }

    #[test]
    fn refuses_binary_and_ignores_extensions() {
        assert!(decode_text(&[0x4D, 0x5A, 0, 1, 2, 3]).is_err());
        assert_eq!(sniff(b"%PDF-1.7 ..."), Some(FileKind::Pdf));
        assert_eq!(sniff(&[0x4D, 0x5A, 0, 1]), None);
    }

    #[test]
    fn only_documents_and_media_can_be_opened() {
        for ok in ["a.pdf", "b.DOCX", "c.png"] {
            assert!(may_open(Path::new(ok)));
        }
        for bad in
            ["a.exe", "a.bat", "a.ps1", "a.js", "a.lnk", "a.url", "a.docm", "a.html", "a.svg", "a.pdf.exe", "a", "a.scr", "a.msi"]
        {
            assert!(!may_open(Path::new(bad)), "{bad}");
        }
    }
}
