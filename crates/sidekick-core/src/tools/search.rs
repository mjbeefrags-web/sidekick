//! Bounded file listing and search inside approved folders.

use std::{
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, UNIX_EPOCH},
};

use serde::Serialize;

use crate::{
    context::{
        clip,
        files::decode_text,
        folders::{Resolved, is_secret, is_skipped_dir, shown_path},
    },
    platform::final_path,
};

const MAX_ENTRIES: usize = 60_000;
const MAX_TIME: Duration = Duration::from_secs(8);
const MAX_DEPTH: usize = 16;
const MAX_CONTENT_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_RESULTS: usize = 40;

const REPARSE_POINT: u32 = 0x400;
const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
/// Reading one of these would make a sync client download it.
const CLOUD_ONLY: u32 = 0x1000 | 0x0004_0000 | 0x0040_0000;

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub path: String,
    pub is_folder: bool,
    pub size_bytes: u64,
    /// Days since the file changed. Easier for a model to use correctly than a timestamp.
    pub modified_days_ago: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    #[serde(skip)]
    modified: u64,
}

#[derive(Debug, Serialize)]
pub struct Found {
    pub results: Vec<Hit>,
    /// Why the list may be missing something, if it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incomplete: Option<&'static str>,
}

fn hit(shown: String, meta: &fs::Metadata) -> Hit {
    let modified = meta.modified().ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let now = crate::now_ms() as u64 / 1000;
    Hit {
        path: shown,
        is_folder: meta.is_dir(),
        size_bytes: if meta.is_dir() { 0 } else { meta.len() },
        modified_days_ago: now.saturating_sub(modified) / 86_400,
        lines: vec![],
        modified,
    }
}

pub fn list(folder: &Resolved) -> std::io::Result<Found> {
    let mut results = vec![];
    let mut incomplete = None;
    for entry in fs::read_dir(&folder.real)?.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        let name = entry.file_name();
        if meta.file_attributes() & (REPARSE_POINT | HIDDEN_OR_SYSTEM) != 0 && meta.file_attributes() & CLOUD_ONLY == 0 {
            continue;
        }
        if is_secret(Path::new(&name)) {
            continue;
        }
        if results.len() == 200 {
            incomplete = Some("Only the first 200 entries are listed.");
            break;
        }
        results.push(hit(format!("{}/{}", folder.shown, name.to_string_lossy()), &meta));
    }
    results.sort_by(|a, b| b.is_folder.cmp(&a.is_folder).then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase())));
    Ok(Found { results, incomplete })
}

/// Searches by name, or inside text files. Links are never followed.
pub fn search(roots: &[Resolved], query: &str, in_contents: bool, stop: &AtomicBool) -> Found {
    let terms: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let started = Instant::now();
    let (mut results, mut seen, mut incomplete) = (Vec::<Hit>::new(), 0usize, None);
    'roots: for root in roots {
        let mut queue = vec![(root.real.clone(), 0usize)];
        while let Some((dir, depth)) = queue.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                seen += 1;
                if stop.load(Ordering::Relaxed) || seen > MAX_ENTRIES || started.elapsed() > MAX_TIME {
                    incomplete = Some("The search stopped early because there are many files. Use a narrower folder or query.");
                    break 'roots;
                }
                let Ok(meta) = entry.metadata() else { continue };
                let attributes = meta.file_attributes();
                let cloud_only = attributes & CLOUD_ONLY != 0;
                if attributes & HIDDEN_OR_SYSTEM != 0 || (attributes & REPARSE_POINT != 0 && !cloud_only) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if meta.is_dir() {
                    if is_skipped_dir(&name) {
                        continue;
                    }
                    if depth < MAX_DEPTH {
                        queue.push((entry.path(), depth + 1));
                    }
                    if in_contents {
                        continue;
                    }
                }
                let path = entry.path();
                let Ok(relative) = path.strip_prefix(&root.real) else { continue };
                if is_secret(relative) {
                    continue;
                }
                let shown = shown_path(&root.shown, relative);
                if in_contents {
                    if cloud_only || meta.len() > MAX_CONTENT_BYTES {
                        continue;
                    }
                    // Checked on the open file, so a link swapped in during the search leads nowhere.
                    let Some(text) = read_inside(&path, &root.real).and_then(|b| decode_text(&b).ok()) else { continue };
                    let lines = matching_lines(&text, &terms);
                    if !lines.is_empty() {
                        results.push(Hit { lines, ..hit(shown, &meta) });
                    }
                    if results.len() >= MAX_RESULTS {
                        incomplete = Some("There are more matches than listed.");
                        break 'roots;
                    }
                } else {
                    let haystack = shown.to_lowercase();
                    if terms.iter().all(|t| haystack.contains(t.as_str())) {
                        results.push(hit(shown, &meta));
                    }
                }
            }
        }
    }
    results.sort_by_key(|h| std::cmp::Reverse(h.modified));
    if results.len() > MAX_RESULTS {
        results.truncate(MAX_RESULTS);
        incomplete = Some("Only the most recently changed matches are listed.");
    }
    Found { results, incomplete }
}

fn read_inside(path: &Path, root: &Path) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    if !final_path(&file).ok()?.starts_with(root) {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_CONTENT_BYTES).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn matching_lines(text: &str, terms: &[String]) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let line = line.to_lowercase();
            terms.iter().all(|t| line.contains(t.as_str()))
        })
        .take(5)
        .map(|(i, line)| format!("{}: {}", i + 1, clip(line.trim(), 200).0))
        .collect()
}
