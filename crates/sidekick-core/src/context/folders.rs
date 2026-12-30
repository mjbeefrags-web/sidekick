//! The file access boundary.
//!
//! A model never supplies a Windows path. It uses `Label/relative/path`, where the label names a
//! folder the user approved through the system folder picker. Resolution rejects every form that
//! could mean something else, follows links to the real location, and checks containment on the
//! opened file handle, so swapping a link after the check gains nothing.

use std::{
    fs::{File, OpenOptions},
    io::Read,
    os::windows::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf},
};

use crate::{CoreError, Result, persistence::library::Folder};

/// Files that hold credentials. Tools never list or read them, even in an approved folder. The
/// user can still attach one by hand.
const SECRET_EXTENSIONS: &[&str] = &[
    "pem", "key", "pfx", "p12", "p8", "ppk", "kdbx", "kdb", "keystore", "jks", "asc", "gpg", "ovpn", "rdp", "tfvars", "tfstate",
];
const SECRET_NAMES: &[&str] = &[
    "credentials",
    ".netrc",
    "_netrc",
    ".npmrc",
    ".pypirc",
    ".git-credentials",
    ".pgpass",
    "wallet.dat",
    "login data",
    "cookies",
    "web data",
    "ntuser.dat",
    "logins.json",
    "key3.db",
    "key4.db",
    "signons.sqlite",
    ".vault-token",
    ".htpasswd",
    ".s3cfg",
    ".boto",
    ".terraformrc",
    "terraform.rc",
    "kubeconfig",
    "application_default_credentials.json",
    "access_tokens.db",
    "sitemanager.xml",
    "recentservers.xml",
];
const SECRET_PREFIXES: &[&str] =
    &["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519", ".env", "credentials.", "service-account", "service_account"];
const SECRET_DATA: &[&str] = &["json", "yaml", "yml", "toml", "ini", "txt", "xml"];
// `.git` is here because its config often holds a token in the remote address.
const SECRET_DIRS: &[&str] = &[".git", ".ssh", ".aws", ".gnupg", ".azure", ".kube", ".docker", "gcloud"];
/// Generated or internal directories that only add noise to a search.
const SKIPPED_DIRS: &[&str] =
    &["node_modules", ".git", ".hg", ".svn", "target", "dist", "__pycache__", ".venv", "venv", ".next", "$recycle.bin"];

const DEVICE_NAMES: &[&str] = &["con", "prn", "aux", "nul", "conin$", "conout$"];

fn outside() -> CoreError {
    CoreError::denied("That path isn't inside a folder you approved.")
}

fn is_device_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").trim_end().to_ascii_lowercase();
    if DEVICE_NAMES.contains(&stem.as_str()) {
        return true;
    }
    (stem.starts_with("com") || stem.starts_with("lpt"))
        && stem.chars().count() == 4
        && stem.chars().last().is_some_and(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
}

pub fn is_secret(path: &Path) -> bool {
    let mut parts = path.components().filter_map(|c| match c {
        Component::Normal(s) => Some(s.to_string_lossy().to_lowercase()),
        _ => None,
    });
    if parts.clone().any(|p| SECRET_DIRS.contains(&p.as_str())) {
        return true;
    }
    let Some(name) = parts.next_back() else { return false };
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    SECRET_NAMES.contains(&name.as_str())
        || SECRET_PREFIXES.iter().any(|p| name.starts_with(p))
        || (name.starts_with("secrets.") && SECRET_DATA.contains(&ext))
        || name.contains(".tfstate.")
        || ext == "env"
        || SECRET_EXTENSIONS.contains(&ext)
}

pub fn is_skipped_dir(name: &str) -> bool {
    let name = name.to_lowercase();
    SKIPPED_DIRS.contains(&name.as_str()) || SECRET_DIRS.contains(&name.as_str())
}

/// Decides whether a folder may be approved at all. Returns its canonical path and short name.
pub fn vet_folder(path: &Path, protected: &[PathBuf]) -> Result<(String, String)> {
    let real = path.canonicalize().map_err(|_| CoreError::invalid("That folder couldn't be opened."))?;
    if !real.is_dir() {
        return Err(CoreError::invalid("Choose a folder, not a file."));
    }
    let text = real.to_string_lossy().into_owned();
    if text.starts_with(r"\\?\UNC\") || (text.starts_with(r"\\") && !text.starts_with(r"\\?\")) {
        return Err(CoreError::invalid("Network folders aren't supported yet."));
    }
    let Some(name) = real.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Err(CoreError::invalid("A whole drive is too broad. Choose a specific folder."));
    };
    for guarded in protected.iter().filter_map(|p| p.canonicalize().ok()) {
        // Neither the protected location, something inside it, nor a parent that would include it.
        if real.starts_with(&guarded) || guarded.starts_with(&real) {
            return Err(CoreError::invalid(
                "That folder contains Windows, app or account data. Choose a more specific folder, such as Documents or a project.",
            ));
        }
    }
    if is_secret(&real) {
        return Err(CoreError::invalid("That folder usually holds credentials, so it can't be approved."));
    }
    Ok((text, name))
}

/// Locations that must never be covered by an approved folder.
pub fn protected_locations(data_dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![data_dir.to_path_buf()];
    for var in ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "APPDATA", "LOCALAPPDATA"] {
        out.extend(std::env::var_os(var).map(PathBuf::from));
    }
    out
}

/// A file or directory proven to be inside an approved folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub real: PathBuf,
    /// `Label/relative/path`
    pub shown: String,
    root: PathBuf,
}

/// Turns `Label/relative/path` into a real path inside an approved folder.
pub fn resolve(folders: &[Folder], input: &str) -> Result<Resolved> {
    let normal = input.trim().replace('\\', "/");
    if normal.is_empty() || normal.starts_with('/') || normal.len() > 1000 {
        return Err(outside());
    }
    let mut parts = normal.split('/').filter(|p| !p.is_empty() && *p != ".");
    let label = parts.next().ok_or_else(outside)?;
    let folder = folders.iter().find(|f| f.label.eq_ignore_ascii_case(label)).ok_or_else(outside)?;
    let root = PathBuf::from(&folder.path);
    let mut path = root.clone();
    for part in parts {
        let bad = part == ".."
            || part.chars().any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            // Windows drops trailing dots and spaces, which would make the checked and opened names differ.
            || part.ends_with('.')
            || part.ends_with(' ')
            || is_device_name(part);
        if bad {
            return Err(outside());
        }
        path.push(part);
    }
    let real = path.canonicalize().map_err(|_| CoreError::new("not_found", "There's no file or folder at that path."))?;
    if !real.starts_with(&root) {
        return Err(outside());
    }
    let relative = real.strip_prefix(&root).map_err(|_| outside())?;
    if is_secret(relative) {
        return Err(CoreError::denied("That looks like a credentials file, so Sidekick won't open it."));
    }
    let shown = shown_path(&folder.label, relative);
    Ok(Resolved { real, shown, root })
}

pub fn shown_path(label: &str, relative: &Path) -> String {
    let mut out = label.to_owned();
    for c in relative.components() {
        out.push('/');
        out.push_str(&c.as_os_str().to_string_lossy());
    }
    out
}

impl Resolved {
    /// Opens the file and confirms, from the handle itself, that it is still inside the folder.
    pub fn open(&self) -> Result<File> {
        let file = File::open(&self.real).map_err(|_| CoreError::system("That file couldn't be opened."))?;
        let actual = crate::platform::final_path(&file)?;
        if !actual.starts_with(&self.root) {
            return Err(outside());
        }
        Ok(file)
    }

    /// Like [`Self::open`], but nobody can rename, replace or delete the file while it is held.
    pub fn guard(&self) -> Result<File> {
        const SHARE_READ_AND_WRITE: u32 = 0x1 | 0x2;
        let file = OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ_AND_WRITE)
            .open(&self.real)
            .map_err(|_| CoreError::system("That file couldn't be opened."))?;
        if crate::platform::final_path(&file)? != self.real {
            return Err(outside());
        }
        Ok(file)
    }

    pub fn read(&self, max_bytes: u64) -> Result<Vec<u8>> {
        let file = self.open()?;
        let meta = file.metadata().map_err(|_| CoreError::system("That file couldn't be read."))?;
        if !meta.is_file() {
            return Err(CoreError::invalid("That is a folder, not a file."));
        }
        let mut bytes = Vec::new();
        file.take(max_bytes).read_to_end(&mut bytes).map_err(|_| CoreError::system("That file couldn't be read."))?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup() -> (tempfile::TempDir, Vec<Folder>) {
        let dir = tempfile::tempdir().unwrap();
        let inside = dir.path().join("work");
        fs::create_dir_all(inside.join("sub")).unwrap();
        fs::create_dir_all(dir.path().join("work-private")).unwrap();
        fs::write(inside.join("sub/a.txt"), "ok").unwrap();
        fs::write(inside.join(".env"), "TOKEN=1").unwrap();
        fs::write(dir.path().join("outside.txt"), "no").unwrap();
        fs::write(dir.path().join("work-private/x.txt"), "no").unwrap();
        let path = inside.canonicalize().unwrap().to_string_lossy().into_owned();
        let folders = vec![Folder { id: "1".into(), path, label: "work".into(), added_at: 0 }];
        (dir, folders)
    }

    #[test]
    fn resolves_files_inside_with_either_slash() {
        let (_d, f) = setup();
        assert_eq!(resolve(&f, "work/sub/a.txt").unwrap().shown, "work/sub/a.txt");
        assert_eq!(resolve(&f, r"Work\sub\a.txt").unwrap().shown, "work/sub/a.txt");
        assert_eq!(resolve(&f, "work").unwrap().shown, "work");
    }

    #[test]
    fn rejects_every_escape() {
        let (d, f) = setup();
        let absolute = d.path().join("outside.txt").to_string_lossy().into_owned();
        for bad in [
            "",
            "/",
            "work/../outside.txt",
            "work/sub/../../outside.txt",
            r"work\..\outside.txt",
            "../outside.txt",
            "work-private/x.txt",
            "work/../work-private/x.txt",
            &absolute,
            r"\\?\C:\Windows\win.ini",
            r"\\server\share\x",
            r"\\.\PhysicalDrive0",
            "C:/Windows/win.ini",
            "work/C:/Windows/win.ini",
            "work/sub/a.txt:hidden",
            "work/sub/a.txt::$DATA",
            "work/NUL",
            "work/con.txt",
            "work/COM1",
            "work/sub/a.txt.",
            "work/sub/a.txt ./x",
            "work/sub/*",
            "work/sub\0/a.txt",
            "file:///C:/Windows/win.ini",
        ] {
            assert!(resolve(&f, bad).is_err(), "{bad:?} should be refused");
        }
    }

    #[test]
    fn a_junction_to_the_outside_is_refused() {
        let (d, f) = setup();
        let link = d.path().join("work").join("escape");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(d.path().join("work-private"))
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(made, "couldn't create the junction this test needs");
        assert_eq!(resolve(&f, "work/escape/x.txt").unwrap_err().code, "not_permitted");
    }

    #[test]
    fn a_link_swapped_after_the_check_is_caught_when_opening() {
        let (d, f) = setup();
        let mut r = resolve(&f, "work/sub/a.txt").unwrap();
        r.real = d.path().join("outside.txt").canonicalize().unwrap();
        assert_eq!(r.open().unwrap_err().code, "not_permitted");
    }

    #[test]
    fn credential_files_are_never_resolved() {
        let (_d, f) = setup();
        assert_eq!(resolve(&f, "work/.env").unwrap_err().code, "not_permitted");
        for p in [
            "a/.env.local",
            "id_rsa",
            "certs/server.KEY",
            ".ssh/config",
            "x/.aws/credentials",
            "prod.env",
            ".git/config",
            ".cargo/credentials.toml",
            ".envrc",
            "prod.tfvars",
            "terraform.tfstate",
            "terraform.tfstate.backup",
            ".vault-token",
            "logins.json",
            "key4.db",
            "id_ed25519_work",
            "AuthKey.p8",
            "secrets.yaml",
            "service-account-prod.json",
        ] {
            assert!(is_secret(Path::new(p)), "{p}");
        }
        assert!(!is_secret(Path::new("src/environment.ts")));
        assert!(!is_secret(Path::new("keyboard.md")));
        assert!(!is_secret(Path::new("src/secrets.rs")));
        assert!(!is_secret(Path::new(".github/workflows/a.yml")));
    }

    #[test]
    fn broad_and_protected_folders_cannot_be_approved() {
        let protected = protected_locations(Path::new(r"C:\nowhere"));
        assert!(vet_folder(Path::new(r"C:\"), &protected).is_err());
        assert!(vet_folder(Path::new(r"C:\Windows"), &protected).is_err());
        assert!(vet_folder(Path::new(r"C:\Windows\System32"), &protected).is_err());
        // The user profile contains AppData, so approving it would expose browser and app data.
        let home = std::env::var("USERPROFILE").unwrap();
        assert!(vet_folder(Path::new(&home), &protected).is_err());
    }
}
