//! Find out which program made each hidden folder in your home folder.

mod catalog;
mod report;
mod scan;

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use clap::Parser;

use catalog::{Context, Group};
use scan::Item;

/// Find out which program made each hidden folder in your home folder,
/// how big it is, and whether you can remove it.
///
/// Only names, sizes and dates are read. Your files are never opened, nothing
/// is ever deleted and the network is never used.
#[derive(Parser)]
#[command(version, about, max_term_width = 90)]
struct Args {
    /// Explain one item, such as .gradle, even if you do not have it
    name: Option<String>,

    /// Show only items whose program was not found
    #[arg(long, conflicts_with = "name")]
    leftovers: bool,

    /// Show only items that are usually safe to delete
    #[arg(long, conflicts_with_all = ["name", "leftovers"])]
    caches: bool,

    /// Skip measuring sizes, for an instant answer
    #[arg(long)]
    no_size: bool,

    /// Stop measuring after this many seconds
    #[arg(long, default_value = "60", value_parser = parse_seconds)]
    seconds: Duration,

    /// Look in this folder instead of your home folder
    #[arg(long, value_name = "FOLDER")]
    home: Option<PathBuf>,

    /// Print JSON
    #[arg(long)]
    json: bool,
}

fn parse_seconds(text: &str) -> Result<Duration, String> {
    text.parse()
        .ok()
        .filter(|seconds| *seconds > 0.0)
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .ok_or_else(|| "use a number above 0".to_string())
}

fn main() -> ExitCode {
    let output = match run(&Args::parse()) {
        Ok(output) => output,
        Err(message) => {
            eprintln!("whosefolder: {message}");
            return ExitCode::FAILURE;
        }
    };
    // anstream removes the colors when the output is not a terminal or NO_COLOR is set.
    match anstream::stdout().write_all(output.as_bytes()) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            eprintln!("whosefolder: {error}");
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}

fn run(args: &Args) -> Result<String, String> {
    let home = match &args.home {
        Some(home) => std::path::absolute(home).map_err(|error| error.to_string())?,
        None => std::env::home_dir().ok_or("could not find your home folder. Use --home.")?,
    };
    let context = Context::from_system(home);
    let deadline = Instant::now().checked_add(args.seconds);
    match &args.name {
        Some(name) => explain(args, &context, name, deadline),
        None => list(args, &context, deadline),
    }
}

fn explain(
    args: &Args,
    context: &Context,
    name: &str,
    deadline: Option<Instant>,
) -> Result<String, String> {
    let name = Path::new(name)
        .file_name()
        .ok_or("give the name of a file or folder, such as .gradle")?
        .to_string_lossy();
    let path = context.home.join(name.as_ref());
    let exists = fs::symlink_metadata(&path).is_ok();
    let mut item = Item::new(&name, path, context);
    item.exists = Some(exists);
    if !exists && item.identity.by.is_none() {
        return Err(format!(
            "I do not know \"{}\", and it is not in your home folder.",
            report::clean(&name)
        ));
    }
    if exists && !args.no_size {
        scan::measure(std::slice::from_mut(&mut item), deadline, false);
    }
    if args.json {
        return to_json(&item);
    }
    Ok(report::detail(&item, SystemTime::now()))
}

fn list(args: &Args, context: &Context, deadline: Option<Instant>) -> Result<String, String> {
    let mut items = scan::find(context)
        .map_err(|error| format!("could not read {}: {error}", context.home.display()))?;
    if args.leftovers {
        items.retain(|item| item.group == Group::Leftover);
    } else if args.caches {
        items.retain(|item| item.group == Group::Cache);
    }
    if !args.no_size {
        scan::measure(&mut items, deadline, io::stderr().is_terminal());
    }
    if args.json {
        return to_json(&items);
    }
    Ok(report::list(&items, &context.home, SystemTime::now()))
}

fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|text| text + "\n")
        .map_err(|error| error.to_string())
}
