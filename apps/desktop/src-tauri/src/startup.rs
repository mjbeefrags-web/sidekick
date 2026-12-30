use std::{ffi::OsString, path::PathBuf};

pub const HIDDEN_ARG: &str = "--hidden";

#[derive(Debug, Default, PartialEq)]
pub struct Startup {
    pub hidden: bool,
    /// `--data-dir <absolute path>` keeps a second, fully separate Sidekick, for testing or
    /// troubleshooting without touching the normal data.
    pub data_dir: Option<PathBuf>,
    /// `--data-dir` came without a full path. Going on would use the normal data by mistake.
    pub bad_data_dir: bool,
}

impl Startup {
    pub fn from_args(args: impl Iterator<Item = OsString>) -> Self {
        let mut out = Self::default();
        let mut args = args;
        while let Some(arg) = args.next() {
            if arg == HIDDEN_ARG {
                out.hidden = true;
            } else if arg.to_string_lossy().starts_with("--data-dir") {
                let value = if arg == "--data-dir" {
                    args.next()
                } else {
                    arg.to_str().and_then(|a| a.strip_prefix("--data-dir=")).map(OsString::from)
                };
                out.data_dir = value.map(PathBuf::from).filter(|p| p.is_absolute());
                out.bad_data_dir = out.data_dir.is_none();
            }
        }
        out
    }

    /// A separate copy must not share, or delete, the normal copy's API key.
    pub fn credential_name(&self, app: &str) -> String {
        match &self.data_dir {
            Some(dir) => format!("{app} ({})", dir.display()),
            None => app.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Startup {
        Startup::from_args(args.iter().map(OsString::from))
    }

    #[test]
    fn reads_known_arguments_and_ignores_the_rest() {
        assert_eq!(parse(&["--hidden"]), Startup { hidden: true, ..Startup::default() });
        assert_eq!(parse(&["--data-dir", r"D:\x"]).data_dir, Some(r"D:\x".into()));
        assert!(!parse(&["--data-dir", r"D:\x"]).bad_data_dir);
        assert!(parse(&["--data-dir", "relative"]).bad_data_dir);
        assert!(parse(&["--data-dir"]).bad_data_dir);
        assert_eq!(parse(&[r"--data-dir=D:\x"]).data_dir, Some(r"D:\x".into()));
        assert!(parse(&["--data-dir=x"]).bad_data_dir);
        assert!(parse(&["--data-directory", r"D:\x"]).bad_data_dir);
        assert_eq!(parse(&["file.txt", "--unknown"]), Startup::default());
    }

    #[test]
    fn a_separate_copy_has_its_own_credential() {
        assert_eq!(parse(&[]).credential_name("Sidekick"), "Sidekick");
        assert_ne!(parse(&["--data-dir", r"D:\x"]).credential_name("Sidekick"), "Sidekick");
    }
}
