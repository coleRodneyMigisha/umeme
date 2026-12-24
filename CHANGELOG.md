# Changelog

## [Unreleased]

### Fixed
- Save and suspend even when the desktop notification fails or never answers.
- Keep guarding when the history database is damaged, read-only or the disk is full.
- Levels passed during a pause now fire when the pause ends; before, they were lost until the next charge.
- Try again at the next reading when the suspend command fails, for example because another program is blocking sleep.
- A save command that hangs no longer stops umeme from suspending: after 60 seconds it is left running and umeme moves on.
- Refuse a pause longer than 366 days, and no longer crash on huge numbers in `pause` and `history --days`.

## [0.1.1] - 2026-12-09

### Fixed
- Preserve the underlying error details when a repository snapshot fails.

### Packaging
- Exclude development-only Cargo configuration, documentation assets, and the optional kernel module from the crates.io package.
- Correct the README demo image URL.
- Declare the project homepage alongside its repository URL.

### Dependencies
- Refresh the lockfile to non-yanked Serde 1.0.230 components. These versions declare Rust 1.71 as their minimum, so they remain compatible with Umeme's Rust 1.85 MSRV.
