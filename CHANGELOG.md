# Changelog

All notable changes to `onboarding-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- Onboarding flows for Laravel Rust, the twin of `onboarding-for-laravel`: ordered steps with
  typed, async and declarative completion and exclusion checks, progress, sections, dismissible
  optional steps through a host store, `StepCompleted` / `FlowCompleted` on `record`, the
  `GetsOnboarded` trait, the `RequireOnboarding` middleware, `onboarding:list` and
  `OnboardingFake`.
