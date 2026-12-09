# Changelog

## [0.1.1] - 2026-12-09

### Fixed
- Preserve the underlying error details when a repository snapshot fails.

### Packaging
- Exclude development-only Cargo configuration, documentation assets, and the optional kernel module from the crates.io package.
- Correct the README demo image URL.
- Declare the project homepage alongside its repository URL.

### Dependencies
- Refresh the lockfile to non-yanked Serde 1.0.230 components. These versions declare Rust 1.71 as their minimum, so they remain compatible with Umeme's Rust 1.85 MSRV.
