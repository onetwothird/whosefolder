//! Lists hidden items in the home folder and measures them.
//! Reads names, sizes and dates only.

use std::fs::{self, Metadata};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use rayon::Scope;
use serde::Serialize;

use crate::catalog::{Context, Group, Identity};

#[derive(Debug, Serialize)]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
    #[serde(flatten)]
    pub identity: Identity,
    pub group: Group,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exists: Option<bool>,
    #[serde(flatten)]
    pub size: Option<Size>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Size {
    pub bytes: u64,
    pub files: u64,
    /// When something inside last changed, in milliseconds since 1970.
    pub changed: Option<i64>,
    /// False when something could not be read or time ran out.
    pub complete: bool,
}

impl Item {
    pub fn new(name: &str, path: PathBuf, context: &Context) -> Self {
        let identity = context.identify(name);
        Self {
            name: name.to_string(),
            path,
            group: identity.group(),
            identity,
            exists: None,
            size: None,
        }
    }

    pub fn bytes(&self) -> u64 {
        self.size.map_or(0, |size| size.bytes)
    }
}

pub fn find(context: &Context) -> io::Result<Vec<Item>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(&context.home)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || ["_netrc", "_vimrc", "_viminfo"].contains(&name.as_str()) {
            items.push(Item::new(&name, entry.path(), context));
        }
    }
    Ok(items)
}

struct Totals {
    bytes: AtomicU64,
    files: AtomicU64,
    changed: AtomicI64,
    incomplete: AtomicBool,
}

impl Totals {
    fn new() -> Self {
        Self {
            bytes: AtomicU64::new(0),
            files: AtomicU64::new(0),
            changed: AtomicI64::new(i64::MIN),
            incomplete: AtomicBool::new(false),
        }
    }

    fn add(&self, file: &Metadata) {
        self.bytes.fetch_add(file.len(), Relaxed);
        self.files.fetch_add(1, Relaxed);
        if let Ok(time) = file.modified() {
            self.changed.fetch_max(milliseconds(time), Relaxed);
        }
    }

    fn size(&self) -> Size {
        let changed = self.changed.load(Relaxed);
        Size {
            bytes: self.bytes.load(Relaxed),
            files: self.files.load(Relaxed),
            changed: (changed != i64::MIN).then_some(changed),
            complete: !self.incomplete.load(Relaxed),
        }
    }
}

pub fn milliseconds(time: SystemTime) -> i64 {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_millis()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_millis()).map_or(i64::MIN, |ms| -ms),
    }
}

/// Measure every item, using all processor cores.
pub fn measure(items: &mut [Item], deadline: Option<Instant>, show_progress: bool) {
    let totals: Vec<Totals> = items.iter().map(|_| Totals::new()).collect();
    let paths: Vec<PathBuf> = items.iter().map(|item| item.path.clone()).collect();
    thread::scope(|threads| {
        // Dropping `done` at the end of this block stops the counter.
        let (_done, waiting) = mpsc::channel::<()>();
        if show_progress {
            let totals = &totals;
            threads.spawn(move || {
                while waiting.recv_timeout(Duration::from_millis(150))
                    == Err(RecvTimeoutError::Timeout)
                {
                    let files: u64 = totals.iter().map(|total| total.files.load(Relaxed)).sum();
                    eprint!("\rMeasuring: {files} files");
                    let _ = io::stderr().flush();
                }
                eprint!("\r{:40}\r", "");
            });
        }
        rayon::scope(|scope| {
            for (path, total) in paths.iter().zip(&totals) {
                scope.spawn(move |scope| match fs::symlink_metadata(path) {
                    // Links are counted as links and never followed.
                    Ok(file) if file.is_dir() => walk(path, total, deadline, scope),
                    Ok(file) => total.add(&file),
                    Err(_) => total.incomplete.store(true, Relaxed),
                });
            }
        });
    });
    for (item, total) in items.iter_mut().zip(&totals) {
        item.size = Some(total.size());
    }
}

fn walk<'scope>(
    folder: &Path,
    total: &'scope Totals,
    deadline: Option<Instant>,
    scope: &Scope<'scope>,
) {
    if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
        total.incomplete.store(true, Relaxed);
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        total.incomplete.store(true, Relaxed);
        return;
    };
    for entry in entries {
        // On Windows both calls use what the folder listing already returned.
        let Some((entry, kind)) = entry.ok().and_then(|entry| {
            let kind = entry.file_type().ok()?;
            Some((entry, kind))
        }) else {
            total.incomplete.store(true, Relaxed);
            continue;
        };
        if kind.is_dir() {
            let path = entry.path();
            scope.spawn(move |scope| walk(&path, total, deadline, scope));
        } else if let Ok(file) = entry.metadata() {
            total.add(&file);
        } else {
            total.incomplete.store(true, Relaxed);
        }
    }
}
