# Changelog

All notable changes to this project will be documented in this file.  
This project adheres to [Keep a Changelog](https://keepachangelog.com/en/1.0.0/) and follows [Semantic Versioning](https://semver.org/).

---

## [3.0.0] — Unreleased

### Project
- From this version on, development of this project is assisted by an AI agent (Claude Code), under the maintainer's review.

### Changed
- **[Breaking]** `new()` and `newFiltered()` now accept `FnMut` closures (instead of `Fn`) and only require `Send` (no more `Sync`). `SingletonThread` itself is still `Send + Sync`.
- **[Breaking]** `thread_launch_delayabe()` renamed to `thread_launch_delayable()`, and it now returns `bool` (`true` if the thread was launched immediately), like `thread_launch()`.
- **[Breaking]** `thread_getName()` now takes `&self` and returns `Option<&str>` (was `&mut self` → `&Option<String>`).
- **[Breaking]** `duration_setFPS()` now takes a `u32` (was `u8`, capped at 255 fps). The interval is computed in nanoseconds (60 fps = 16.666 ms instead of a truncated 16 ms); `0` is treated as 1 fps.
- **[Breaking]** The priority feature is now only `thread_priority`: the implicit `thread-priority` feature is gone (`dep:` syntax).
- Dropping a `SingletonThread` now always stops its loop (and cancels a pending delayed run): a looping thread no longer keeps running forever after the drop. Without the `drop` feature the drop does not block; with it, the drop still waits for the thread to finish.

### Added
- Crate documentation with tested examples; the README example is now run as a doc-test; docs.rs builds the documentation with all features.
- CI workflow running the tests on push and pull requests (default features, `drop`, `thread_priority` + `drop`) with a non-blocking clippy job; the publish workflow reuses it.

### Fixed
- `thread_launch_delayable()` could lose the delayed run when the thread was finishing at the same moment; the pending run then stayed armed and caused an extra run on the next launch. The stop decision of the thread and the delay/launch decision now share the same lock.
- `thread_launch_delayable()` no longer arms a delayed run when nothing is running and the filter refuses the launch (it caused an extra run on the next launch).
- Documentation: the 2.1.0 entry below describes the `drop` feature the wrong way round. The feature makes a dropped `SingletonThread` stop looping and wait for its thread to finish.

### Migration from 2.x
- `thread_launch_delayabe()` → `thread_launch_delayable()` (the return value can be ignored).
- `thread_getName()`: the result is now an `Option<&str>`; use `.map(str::to_string)` if you need an owned `Option<String>`.
- `features = ["thread-priority"]` → `features = ["thread_priority"]`.

## [2.1.0]

### Added
- Added `drop` feature to disable automatic dropping of threads on exit.
- Added `wait` method to wait for a thread to finish.

## [2.0.0]

### Added
- Moved priority stuff into optional feature `thread-priority`.

### Changed
- **[Breaking]** Refactored most of the method names.
- Refactored internal thread management for better performance and maintainability.
- Updated dependency.
- Updated to Rust 2024 edition.
