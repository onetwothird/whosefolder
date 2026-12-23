<h1 align="center">whosefolder</h1>

<p align="center">
  <strong>Find out which program made each hidden folder in your home folder, how big it is, and whether you can remove it.</strong>
</p>

<p align="center">
  <a href="https://github.com/onetwothird/whosefolder/actions/workflows/test.yml"><img alt="Tests" src="https://github.com/onetwothird/whosefolder/actions/workflows/test.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-b7410e.svg">
  <img alt="Windows, macOS and Linux" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg">
</p>

<p align="center">
  <a href="#installation">Installation</a> ·
  <a href="#usage">Usage</a> ·
  <a href="#how-it-decides">How it decides</a> ·
  <a href="#limitations">Limitations</a> ·
  <a href="#contributing">Contributing</a>
</p>

`.cache`, `.gradle`, `.m2`, `.skiko`: programs fill your home folder with hidden folders and
rarely explain them. Some hold gigabytes you can free. Others hold keys you can never get
back. `whosefolder` tells you which is which.

<p align="center">
  <img alt="whosefolder listing hidden folders with their size, age and the program that made them, grouped into possible leftovers, usually safe to delete, settings and data, keep, and not recognized" src="assets/example.svg" width="740">
</p>

<p align="center"><sub>Real output from a sample home folder with small files.</sub></p>

## Features

- **Names the program** behind more than 150 common hidden files and folders.
- **Shows size and age**, so the biggest and oldest stand out.
- **Points out possible leftovers** when it cannot find the program any more.
- **Protects what matters.** Folders that can hold keys or sign-ins are always listed under
  *Keep*, even when their program is gone.
- **Never deletes anything.** It only reads names, sizes and dates. It does not open your files.
- **Fast.** It uses every processor core. A home folder with 600,000 files took 9 seconds.
- **Works offline** on Windows, macOS and Linux. It is one small program.

## Installation

**Download:** get the file for your system from
[Releases](https://github.com/onetwothird/whosefolder/releases), unpack it, and put the program in a
folder on your PATH. The files are not code-signed, so Windows or macOS may ask you to
confirm the first time.

**With [Rust](https://rustup.rs) 1.88 or newer:**

```sh
cargo install --locked --git https://github.com/onetwothird/whosefolder
```

Version 0.1 was a Node.js package. To remove it, run `npm uninstall -g whosefolder`.

## Usage

List everything:

```sh
whosefolder
```

Explain one item, even if you do not have it:

```
$ whosefolder .gradle
.gradle
  Made by     Gradle
  Holds       Downloaded packages and Gradle versions, plus settings that can hold passwords
  Here        no, you do not have this one
  Advice      Look inside first. It can hold things you made, installed or set up.
```

| Option | Description |
|---|---|
| `--leftovers` | Show only items whose program was not found |
| `--caches` | Show only items that are usually safe to delete |
| `--no-size` | Skip measuring sizes, for an instant answer |
| `--seconds <n>` | Stop measuring after this many seconds (default 60) |
| `--home <folder>` | Look in another folder instead of your home folder |
| `--json` | Print JSON for scripts |

## How it decides

| Group | Meaning |
|---|---|
| **Possible leftovers** | The program is known, but was not found on this computer |
| **Usually safe to delete** | Caches that are made again when needed, and command histories |
| **Settings and data** | Settings, or things you installed or made |
| **Keep** | Can hold keys, sign-ins, or things you cannot get back |
| **Not recognized** | Not in the list yet |

A program counts as found when its command is on your PATH or its app is in the usual place.
When neither is a reliable sign, `whosefolder` does not guess, and the item is not called a
leftover.

The full list is one readable file: [`src/catalog.json`](src/catalog.json).

## Limitations

- Advice is general. Check a folder yourself before you delete it, and keep a backup.
- A program installed in an unusual place can be reported as not found.
- Only hidden items directly inside your home folder are listed. `AppData` on Windows and
  `Library` on macOS are not included.
- Sizes are the sum of file sizes. Files that share disk space are counted more than once.
- "Last changed" is not the same as "last used". A folder can be in use without changing.

## Related projects

| Project | Focus |
|---|---|
| [xdg-ninja](https://github.com/b3nj5m1n/xdg-ninja) | Shows how to move hidden files to standard locations on Linux |
| [AppManager](https://github.com/LancerComet/AppManager) | Shows which apps use your disk space on Windows |
| [leftbehind](https://github.com/onetwothird/leftbehind) | Shows what a command changed outside your project |

## Contributing

The easiest way to help is to add a folder that shows as *Not recognized*. Add one line to
[`src/catalog.json`](src/catalog.json), with a link in your pull request that shows which
program makes it:

```json
".example": {"by": "Example", "holds": "Downloaded packages", "kind": "cache", "commands": ["example"]}
```

`kind` is `secret`, `data`, `settings`, `cache` or `history`. When in doubt, choose the more
careful one. Then run the tests:

```sh
cargo test
```

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org).

## License

Released under the [MIT License](LICENSE).
