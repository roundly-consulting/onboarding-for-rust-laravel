//! The test application: the provider and a `User` host model on an in-memory database.

#![allow(dead_code)]
// The host columns mirror a users table (`is_admin` on `Admin` included).
#![allow(clippy::struct_field_names)]

use laravel::Application;
use laravel::auth::{Authenticatable, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
use laravel::model::{create, model};
use onboarding_for_rust_laravel::{GetsOnboarded, OnboardingServiceProvider};

laravel::db::migrations!(pub fn host_migrations = "tests/migrations");

pub const DIR: &str = env!("CARGO_MANIFEST_DIR");

/// The host's user.
#[model(morph = "user")]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    #[default]
    #[auth(username)]
    pub name: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub avatar_path: Option<String>,
    pub bio: Option<String>,
    #[default]
    pub is_admin: bool,
    #[default]
    pub toured: bool,
}

impl GetsOnboarded for User {}

/// Another host model on the same table, falling back to the `admin` flow.
#[model(table = "users", morph = "admin")]
#[derive(Authenticatable)]
pub struct Admin {
    pub id: i64,
    #[default]
    pub name: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub avatar_path: Option<String>,
    pub bio: Option<String>,
    #[default]
    pub is_admin: bool,
    #[default]
    pub toured: bool,
}

impl GetsOnboarded for Admin {
    fn default_onboarding_key(&self) -> Option<String> {
        Some("admin".to_owned())
    }
}

/// The application builder every test starts from.
pub fn configure() -> ApplicationBuilder {
    testing_for_rust_laravel::app::configure(DIR, OnboardingServiceProvider)
        .with_envs([("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])
        .with_migrations(host_migrations())
        .refresh_database()
}

/// The default test application.
pub fn create() -> Application {
    configure().create()
}

/// A saved user.
pub async fn user(name: &str) -> laravel::Result<User> {
    create!(User {
        name: name,
        password: "secret",
    })
    .await
}

/// A saved user with an avatar.
pub async fn user_with_avatar(name: &str) -> laravel::Result<User> {
    create!(User {
        name: name,
        password: "secret",
        avatar_path: "avatars/1.png",
    })
    .await
}

/// A saved admin.
pub async fn admin(name: &str) -> laravel::Result<Admin> {
    create!(Admin {
        name: name,
        password: "secret",
        is_admin: true,
    })
    .await
}
