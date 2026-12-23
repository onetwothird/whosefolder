//! Works out which program made an item, and whether that program is still here.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

static CATALOG: LazyLock<BTreeMap<String, Entry>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("catalog.json")).expect("the built-in catalog is valid")
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    by: String,
    holds: String,
    kind: Kind,
    /// Commands that show the program is installed when they are on PATH.
    #[serde(default)]
    commands: Vec<String>,
    /// Usual places of the program, for each operating system.
    #[serde(default)]
    paths: HashMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Secret,
    Data,
    Settings,
    Cache,
    History,
}

impl Kind {
    pub fn advice(self) -> &'static str {
        match self {
            Self::Secret => {
                "Keep it. It can hold keys, sign-ins or other things you cannot get back."
            }
            Self::Data => "Look inside first. It can hold things you made, installed or set up.",
            Self::Settings => "Keep it if you still use the program.",
            Self::Cache => {
                "Usually safe to delete while the program is closed. It is made again when needed."
            }
            Self::History => "Safe to delete if you do not need your past commands or searches.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Leftover,
    Cache,
    Used,
    Keep,
    Unknown,
}

/// What is known about one hidden item.
#[derive(Debug, Serialize)]
pub struct Identity {
    pub by: Option<String>,
    pub holds: Option<&'static str>,
    pub kind: Option<Kind>,
    /// `None` means there is no reliable way to tell.
    pub installed: Option<bool>,
    pub known: bool,
}

impl Identity {
    /// Anything that can hold keys is never called a leftover.
    pub fn group(&self) -> Group {
        match self.kind {
            _ if !self.known => Group::Unknown,
            Some(Kind::Secret) => Group::Keep,
            _ if self.installed == Some(false) => Group::Leftover,
            Some(Kind::Cache | Kind::History) => Group::Cache,
            _ => Group::Used,
        }
    }
}

/// Where to look for programs.
pub struct Context {
    pub home: PathBuf,
    folders: Vec<PathBuf>,
    endings: Vec<String>,
    variables: HashMap<String, String>,
}

impl Context {
    pub fn from_system(home: PathBuf) -> Self {
        let folders = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        let variables = std::env::vars_os()
            .filter_map(|(name, value)| {
                Some((
                    name.into_string().ok()?.to_uppercase(),
                    value.into_string().ok()?,
                ))
            })
            .collect();
        Self::new(home, folders, variables)
    }

    pub fn new(home: PathBuf, folders: Vec<PathBuf>, variables: HashMap<String, String>) -> Self {
        let endings = if cfg!(windows) {
            variables
                .get("PATHEXT")
                .map_or(".COM;.EXE;.BAT;.CMD", String::as_str)
                .split(';')
                .filter(|ending| !ending.is_empty())
                .map(str::to_string)
                .collect()
        } else {
            vec![String::new()]
        };
        Self {
            home,
            folders,
            endings,
            variables,
        }
    }

    /// Look for a command on PATH without running it.
    fn has_command(&self, command: &str) -> bool {
        self.folders
            .iter()
            .filter(|folder| !folder.as_os_str().is_empty())
            .any(|folder| {
                self.endings
                    .iter()
                    .any(|ending| folder.join(format!("{command}{ending}")).is_file())
            })
    }

    /// Fill in `~` and `%NAME%`. Gives `None` when a variable is not set.
    fn expand(&self, place: &str) -> Option<PathBuf> {
        if let Some(rest) = place.strip_prefix("~/") {
            return Some(self.home.join(rest));
        }
        let Some(rest) = place.strip_prefix('%') else {
            return Some(PathBuf::from(place));
        };
        let (name, rest) = rest.split_once('%')?;
        let base = self.variables.get(&name.to_uppercase())?;
        Some(Path::new(base).join(rest.trim_start_matches('/')))
    }

    fn is_installed(&self, entry: &Entry) -> Option<bool> {
        let places = entry
            .paths
            .get(std::env::consts::OS)
            .map_or(&[][..], Vec::as_slice);
        if entry.commands.is_empty() && places.is_empty() {
            return None;
        }
        Some(
            entry.commands.iter().any(|name| self.has_command(name))
                || places
                    .iter()
                    .filter_map(|place| self.expand(place))
                    .any(|place| place.exists()),
        )
    }

    pub fn identify(&self, name: &str) -> Identity {
        if let Some(entry) = look_up(name) {
            return Identity {
                by: Some(entry.by.clone()),
                holds: Some(&entry.holds),
                kind: Some(entry.kind),
                installed: self.is_installed(entry),
                known: true,
            };
        }
        let guess = command_in(name).filter(|command| self.has_command(command));
        Identity {
            by: guess.map(|command| format!("{command}, going by the name")),
            holds: None,
            kind: None,
            installed: guess.map(|_| true),
            known: false,
        }
    }
}

fn look_up(name: &str) -> Option<&'static Entry> {
    CATALOG
        .get(name)
        .or_else(|| {
            CATALOG.iter().find_map(|(key, entry)| {
                let start = key.strip_suffix('*')?;
                name.starts_with(start).then_some(entry)
            })
        })
        .or_else(|| {
            // Windows and macOS usually ignore letter case in names.
            CATALOG
                .iter()
                .find_map(|(key, entry)| key.eq_ignore_ascii_case(name).then_some(entry))
        })
}

/// `.examplerc` and `.example.json` probably belong to a command called `example`.
fn command_in(name: &str) -> Option<&str> {
    let name = name.trim_start_matches(['.', '_']);
    let name = ["_history", ".json", ".toml", ".yaml", ".yml", "rc"]
        .iter()
        .find_map(|ending| name.strip_suffix(ending))
        .unwrap_or(name);
    let plain = name.len() > 1
        && name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'));
    plain.then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn empty() -> Context {
        Context::new(PathBuf::from("/none"), Vec::new(), HashMap::new())
    }

    #[test]
    fn every_entry_is_complete() {
        assert!(CATALOG.len() > 150);
        for (name, entry) in CATALOG.iter() {
            assert!(name.starts_with(['.', '_']), "{name}");
            assert!(!entry.by.is_empty() && !entry.holds.is_empty(), "{name}");
            assert!(!entry.holds.ends_with('.'), "{name}");
            for system in entry.paths.keys() {
                assert!(
                    ["windows", "macos", "linux"].contains(&system.as_str()),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn anything_with_keys_is_never_called_safe_to_delete() {
        let words = ["key", "password", "sign-in", "token", "certificate"];
        for (name, entry) in CATALOG.iter() {
            let holds = entry.holds.to_lowercase();
            if words.iter().any(|word| holds.contains(word)) {
                assert!(!matches!(entry.kind, Kind::Cache | Kind::History), "{name}");
            }
        }
    }

    #[test]
    fn matches_names_patterns_and_other_letter_case() {
        let by = |name| look_up(name).map(|entry| entry.by.as_str());
        assert_eq!(by(".cargo"), Some("Cargo (Rust)"));
        assert_eq!(by(".zcompdump-host-5.9"), Some("Zsh"));
        assert_eq!(by(".aider.chat.history.md"), Some("aider"));
        assert_eq!(by(".aider-desk"), None);
        assert_eq!(by(".virtualbox"), Some("VirtualBox"));
    }

    #[test]
    fn finds_commands_without_running_them() {
        let folder = tempfile::tempdir().unwrap();
        let ending = if cfg!(windows) { ".EXE" } else { "" };
        for name in ["cargo", "sometool"] {
            fs::write(folder.path().join(format!("{name}{ending}")), "").unwrap();
        }
        let context = Context::new(
            folder.path().to_path_buf(),
            vec![PathBuf::new(), folder.path().to_path_buf()],
            HashMap::new(),
        );
        assert_eq!(context.identify(".cargo").installed, Some(true));
        assert_eq!(context.identify(".rustup").installed, Some(false));
        assert_eq!(context.identify(".gradle").installed, None);
        for name in [".sometool", ".sometoolrc", ".sometool.json"] {
            let guess = context.identify(name);
            assert_eq!(guess.by.as_deref(), Some("sometool, going by the name"));
            assert_eq!(guess.group(), Group::Unknown);
        }
        assert_eq!(context.identify(".never-heard-of-it").by, None);
    }

    #[test]
    fn keys_are_kept_even_when_the_program_is_gone() {
        let group = |name| empty().identify(name).group();
        assert_eq!(group(".aws"), Group::Keep);
        assert_eq!(group(".rustup"), Group::Leftover);
        assert_eq!(group(".cache"), Group::Cache);
        assert_eq!(group(".gradle"), Group::Used);
        // Git for Windows brings Bash without adding it to PATH.
        assert_eq!(group(".bash_history"), Group::Cache);
    }

    #[test]
    fn an_unset_variable_never_points_somewhere_else() {
        let variables = HashMap::from([("APPS".to_string(), "/apps".to_string())]);
        let context = Context::new(PathBuf::from("/home/me"), Vec::new(), variables);
        assert_eq!(context.expand("%NOT_SET%/x"), None);
        assert_eq!(context.expand("%Apps%/x"), Some(PathBuf::from("/apps/x")));
        assert_eq!(context.expand("~/x"), Some(PathBuf::from("/home/me/x")));
    }
}
