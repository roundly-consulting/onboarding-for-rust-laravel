# Changelog

All notable changes to `onboarding-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-17

### Changed

- Builds on Laravel Rust 0.4 (`laravel-rust = "0.4"`).

## 0.1.0 - 2026-12-16

### Added

- Onboarding flows for Laravel Rust, the twin of `onboarding-for-laravel`: ordered steps with
  typed, async and declarative completion and exclusion checks, progress, sections, dismissible
  optional steps through a host store, `StepCompleted` / `FlowCompleted` on `record`, the
  `GetsOnboarded` trait, the `RequireOnboarding` middleware, `onboarding:list` and
  `OnboardingFake`.
- `Subject::with_attribute(path, value)` exposes a `#[serde(skip)]` column to the declarative
  checks.
- `async_trait` is re-exported, so a host store needs no toolkit line.

### Changed

- Builds on Laravel Rust 0.3 (`laravel-rust = "0.3"`).
- `OnboardingApi::store()` and `has_store()` return `laravel::Result`.

### Fixed

- A registered store whose factory fails now fails the read instead of acting as no store.
- `DismissStep` returns `None` when there is no store to write to.
- `onboarding()` returns an error outside a running application instead of panicking; a manager
  used outside one has no store.
- The flow resolver runs with the registry unlocked, so a resolver that registers a flow or asks the
  manager anything no longer deadlocks.
- A step whose route isn't mounted redirects to its url or action, as PHP's `Route::has` check does.
- The in-memory store (and so the fake) records completions outside an application.
- `Subject::with_attribute` walks lists by index, as PHP's `data_set`, instead of replacing them.
