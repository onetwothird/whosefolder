//! Runs the real program against a temporary home folder.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

struct Home(TempDir);

impl Home {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn add(&self, name: &str, bytes: usize) {
        let file = self.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "x".repeat(bytes)).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_whosefolder"))
            .arg("--home")
            .arg(self.path())
            .args(args)
            .output()
            .unwrap()
    }

    fn text(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.text(&[args, &["--json"]].concat())).unwrap()
    }
}

fn named<'a>(items: &'a Value, name: &str) -> &'a Value {
    let mut found = items
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["name"] == name);
    found.next().unwrap_or_else(|| panic!("{name} is missing"))
}

#[test]
fn lists_hidden_items_with_sizes_and_nothing_else() {
    let home = Home::new();
    home.add(".ssh/id_ed25519", 400);
    home.add(".cache/a/b/c.bin", 3000);
    home.add(".cache/d.bin", 2000);
    home.add(".mystery-thing/x", 5);
    home.add("Documents/private.txt", 9999);

    let items = home.json(&[]);
    assert_eq!(items.as_array().unwrap().len(), 3);
    let cache = named(&items, ".cache");
    assert_eq!(
        (&cache["bytes"], &cache["files"]),
        (&5000.into(), &2.into())
    );
    assert_eq!(
        (&cache["complete"], &cache["group"]),
        (&true.into(), &"cache".into())
    );
    assert_eq!(named(&items, ".ssh")["group"], "keep");
    assert_eq!(named(&items, ".mystery-thing")["group"], "unknown");

    let text = home.text(&[]);
    assert!(
        text.contains("   5.0 KB  today     .cache          Many programs\n"),
        "{text}"
    );
    assert!(text.contains("Not recognized"));
    assert!(!text.contains('\x1b'), "no colors outside a terminal");

    let caches = home.text(&["--caches"]);
    assert!(caches.contains("1 hidden item in"));
    assert!(!caches.contains(".ssh"));
}

#[test]
fn can_skip_measuring() {
    let home = Home::new();
    home.add(".cache/x", 10);
    assert!(
        named(&home.json(&["--no-size"]), ".cache")
            .get("bytes")
            .is_none()
    );
    assert!(!home.text(&["--no-size"]).contains("10 B"));
}

#[test]
fn explains_one_item_that_is_here_or_not() {
    let home = Home::new();
    home.add(".ssh/config", 10);
    let here = home.text(&[".ssh"]);
    assert!(here.contains("Size        10 B in 1 file\n"), "{here}");
    assert!(here.contains("Keep it."));
    assert!(home.text(&[".gradle"]).contains("you do not have this one"));

    let unknown = home.run(&[".not-a-real-thing"]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("I do not know"));
}

#[test]
fn says_when_time_ran_out() {
    let home = Home::new();
    for number in 0..50 {
        home.add(&format!(".cache/{number}/file"), 10);
    }
    assert!(
        home.text(&["--seconds", "0.000000001"])
            .contains("> means at least this size")
    );
}

#[test]
fn links_are_not_followed() {
    let home = Home::new();
    home.add("big/file.bin", 50_000);
    home.add(".cache/small.bin", 100);
    let link = |from: &Path, to: &Path| {
        #[cfg(unix)]
        std::os::unix::fs::symlink(from, to).unwrap();
        #[cfg(windows)] // junctions do not need administrator rights
        assert!(
            Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([to, from])
                .output()
                .unwrap()
                .status
                .success()
        );
    };
    link(
        &home.path().join("big"),
        &home.path().join(".cache").join("link"),
    );
    link(home.path(), &home.path().join(".loop"));
    let items = home.json(&[]);
    assert!(named(&items, ".cache")["bytes"].as_u64().unwrap() < 5000);
    assert!(named(&items, ".loop")["bytes"].as_u64().unwrap() < 5000);
}

#[test]
fn an_empty_home_is_fine() {
    assert!(Home::new().text(&[]).contains("Nothing to show."));
}

#[test]
fn rejects_bad_options() {
    let home = Home::new();
    for args in [
        &["--nope"][..],
        &["a", "b"],
        &["--seconds", "x"],
        &["--seconds", "0"],
        &["--caches", "--leftovers"],
    ] {
        assert_eq!(home.run(args).status.code(), Some(2), "{args:?}");
    }
    let missing = Command::new(env!("CARGO_BIN_EXE_whosefolder"))
        .args(["--home", "this-folder-does-not-exist"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
}
