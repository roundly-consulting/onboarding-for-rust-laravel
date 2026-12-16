<!-- roundly-hero:start -->
<p align="center">
  <a href="https://roundly-consulting.com/open-source/docs/onboarding-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=onboarding-for-rust-laravel">
    <img src="https://raw.githubusercontent.com/roundly-consulting/onboarding-for-rust-laravel/main/art/hero.png" alt="Onboarding for Rust Laravel — Roundly open source" width="100%">
  </a>
</p>
<!-- roundly-hero:end -->

<!-- roundly-badges:start -->
<p align="center">
  <a href="https://crates.io/crates/onboarding-for-rust-laravel"><img src="https://img.shields.io/crates/v/onboarding-for-rust-laravel?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://docs.rs/onboarding-for-rust-laravel"><img src="https://img.shields.io/docsrs/onboarding-for-rust-laravel?style=flat-square&label=docs.rs" alt="docs.rs"></a>
  <a href="https://github.com/roundly-consulting/onboarding-for-rust-laravel/actions/workflows/run-tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/onboarding-for-rust-laravel/run-tests.yml?branch=main&style=flat-square&label=tests" alt="Tests"></a>
  <a href="https://github.com/roundly-consulting/onboarding-for-rust-laravel/actions/workflows/lint.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/onboarding-for-rust-laravel/lint.yml?branch=main&style=flat-square&label=lint" alt="Lint"></a>
  <a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/donate-support%20our%20open%20source-F24E29?style=flat-square&logo=stripe&logoColor=white" alt="Donate"></a>
  <a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/patreon-become%20a%20patron-F96854?style=flat-square&logo=patreon&logoColor=white" alt="Patreon"></a>
  <a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=onboarding-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=flat-square&logo=bitcoin&logoColor=white" alt="Crypto"></a>
</p>
<!-- roundly-badges:end -->

# Onboarding for Rust Laravel

Describe onboarding as flows of ordered steps and derive each user's progress on the fly from the
data you already have: no tables, nothing to persist. Ask a model for its flow to get the next
step, the completion percentage and JSON-ready data for your frontend, and keep unfinished users
on their current step with one middleware. The Laravel Rust twin of `onboarding-for-laravel`.

## Installation

Requires Rust 1.99 and Laravel Rust 0.3.

```bash
cargo add onboarding-for-rust-laravel
```

The crate has no tables. Its `sqlite`, `postgres` and `mysql` features are for its standalone
builds, tests and docs.rs only: your app's own `laravel-rust` driver feature (`database-postgres`,
`database-mysql` or `database-sqlite`) completes the build.

## Usage

Register the provider, then a flow (for example in your own provider's `boot`):

```rust
use laravel::Application;
use onboarding_for_rust_laravel::{Flow, GetsOnboarded, OnboardingServiceProvider, RequireOnboarding, Step, onboarding};

Application::configure().with_providers(|providers| {
    providers.add(OnboardingServiceProvider);
});

onboarding().await?.register_default(Flow::titled("Profile Onboarding").of([
    Step::new("Upload photo").cta("Upload now").url("/profile/photo").complete_when_filled("avatar_path"),
    Step::new("Write a bio").url("/profile/bio").complete_when_filled("bio"),
    Step::new("Take the tour").optional().complete_if(|user: Option<&User>| user.is_some_and(|user| user.toured)),
]));
```

Implement `GetsOnboarded` for the model and read its progress:

```rust
impl GetsOnboarded for User {}

user.onboarding_progress(None).await?;                         // 33.33
user.next_onboarding_step(None).await?.map(|step| step.key()); // Some("write-a-bio")
user.onboarding(None).await?.map(|flow| flow.to_data());       // title, percentage, next step, every step
```

Send users who haven't finished to their current step:

```rust
route.get("/dashboard", dashboard::show).middleware(RequireOnboarding::<User>::new());
```

<!-- roundly-docs:start -->
## Documentation

The full documentation (configuration, every feature and its API, and testing) lives on our
website: **[roundly-consulting.com/open-source/docs/onboarding-for-rust-laravel](https://roundly-consulting.com/open-source/docs/onboarding-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=onboarding-for-rust-laravel)**

Release notes are in [CHANGELOG.md](CHANGELOG.md). To contribute, see the
[contributing guide](https://github.com/roundly-consulting/.github/blob/main/CONTRIBUTING.md).
<!-- roundly-docs:end -->

<!-- roundly-support:start -->
## Support our work

This crate is free and open source, built and maintained by
[Roundly Consulting](https://roundly-consulting.com/open-source?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=onboarding-for-rust-laravel).
If it saves you time, please consider supporting our open-source work — a one-time donation, a
monthly pledge on Patreon or a crypto donation helps fund maintenance, new features and new
packages.

<a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/Donate-Support%20Roundly%20open%20source-F24E29?style=for-the-badge&logo=stripe&logoColor=white" alt="Donate to Roundly open source"></a>
<a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/Patreon-Become%20a%20patron-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Become a patron on Patreon"></a>
<a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=onboarding-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/Crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white" alt="Donate crypto: BTC, ETH, BNB or SOL"></a>
<!-- roundly-support:end -->

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
