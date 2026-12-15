//! The redirecting middleware (PHP `RequireOnboarding`, alias `onboarding`).

use std::marker::PhantomData;

use laravel::auth::Authenticatable;
use laravel::http::{IntoResponse, Middleware, Next, Redirect, Request, Response};
use package_toolkit_for_rust_laravel::reference::RefKey;

use crate::bound::{BoundStep, is_redirectable};
use crate::subject::Subject;
use crate::traits::GetsOnboarded;

/// Sends a logged-in user with an unfinished flow to the first incomplete required step.
///
/// Guests pass, and so does a user whose flow is complete or absent, or whose step has no
/// target. Optional steps never block. A request already on the step's target passes too, so
/// the redirect can't loop. Without a flow key, the user's flow is
/// [`GetsOnboarded::onboarding`]'s (the resolver applies).
///
/// ```ignore
/// route.get("/dashboard", dashboard::show).middleware(RequireOnboarding::<User>::new());
/// route.get("/admin", admin::show).middleware(RequireOnboarding::<User>::flow("admin"));
/// ```
pub struct RequireOnboarding<U> {
    key: Option<String>,
    user: PhantomData<fn() -> U>,
}

impl<U> RequireOnboarding<U> {
    /// The middleware for the user's own flow.
    pub fn new() -> Self {
        Self {
            key: None,
            user: PhantomData,
        }
    }

    /// The middleware for the flow under `key` (PHP `onboarding:admin`).
    pub fn flow(key: impl Into<String>) -> Self {
        Self {
            key: Some(key.into()),
            user: PhantomData,
        }
    }
}

impl<U> Default for RequireOnboarding<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U> Clone for RequireOnboarding<U> {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            user: PhantomData,
        }
    }
}

impl<U> std::fmt::Debug for RequireOnboarding<U> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RequireOnboarding")
            .field("key", &self.key)
            .finish()
    }
}

impl<U> Middleware for RequireOnboarding<U>
where
    U: GetsOnboarded + Authenticatable,
    U::Key: Into<RefKey>,
{
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let Some(user) = request.user::<U>().await? else {
            return Ok(next.run(request).await);
        };

        let Some(flow) = user.onboarding(self.key.as_deref()).await? else {
            return Ok(next.run(request).await);
        };
        if flow.is_completed() {
            return Ok(next.run(request).await);
        }

        let Some(step) = flow.required_steps().into_iter().find(|step| step.is_not_completed()) else {
            return Ok(next.run(request).await);
        };
        if is_at_step(&request, step, flow.subject()) {
            return Ok(next.run(request).await);
        }

        match flow.target_of(step) {
            Some(target) => Ok(Redirect::to(target).into_response()),
            None => Ok(next.run(request).await),
        }
    }
}

/// Is the request already on the step's target? The same precedence as the redirect: the
/// mounted route, else the url, else an `action` that is a URL or path. URLs compare by host (with a
/// non-default port) and path only, so a query string or fragment never sends the request
/// round again.
fn is_at_step(request: &Request, step: &BoundStep, subject: Option<&Subject>) -> bool {
    if let Some(route) = step.step().route_target()
        && route.is_mounted(subject)
    {
        return route.is_current(request);
    }
    let definition = step.step();
    let Some(target) = definition.url.as_deref().or(definition.action.as_deref()) else {
        return false;
    };
    if !is_redirectable(target) {
        return false;
    }
    normalize(&request.url()) == normalize(&laravel::url::to(target))
}

/// Host (with a non-default port) and path, without scheme, query, fragment or a trailing
/// slash; the path percent-decoded.
pub(crate) fn normalize(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let rest = rest.split(['#', '?']).next().unwrap_or_default();
    let (authority, path) = match rest.find('/') {
        Some(index) => rest.split_at(index),
        None => (rest, ""),
    };
    let authority = authority.rsplit('@').next().unwrap_or_default().to_ascii_lowercase();
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|digit| digit.is_ascii_digit()) && !port.is_empty() => {
            (host.to_owned(), port.parse::<u16>().ok())
        }
        _ => (authority.clone(), None),
    };
    let default_port = match scheme.to_ascii_lowercase().as_str() {
        "http" => Some(80),
        "https" => Some(443),
        _ => None,
    };
    let port = port.filter(|port| Some(*port) != default_port);
    let path = percent_decode(path);

    format!(
        "{host}{}/{}",
        port.map_or_default(|port| format!(":{port}")),
        path.trim_matches('/')
    )
}

/// PHP's `rawurldecode`.
fn percent_decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (
                bytes.get(index + 1).and_then(|byte| (*byte as char).to_digit(16)),
                bytes.get(index + 2).and_then(|byte| (*byte as char).to_digit(16)),
            )
        {
            // Two hex digits make one byte.
            #[allow(clippy::cast_possible_truncation)]
            out.push((high * 16 + low) as u8);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_compare_by_host_and_path() {
        assert_eq!(normalize("http://localhost/billing/setup/"), "localhost/billing/setup");
        assert_eq!(
            normalize("http://localhost:80/billing/setup?x=1#y"),
            "localhost/billing/setup"
        );
        assert_eq!(normalize("https://LOCALHOST:443/a"), "localhost/a");
        assert_eq!(normalize("http://localhost:8080/a"), "localhost:8080/a");
        assert_eq!(normalize("http://localhost"), "localhost/");
        assert_eq!(normalize("http://user@host/a%20b"), "host/a b");
        assert_eq!(normalize("http://host/%zz"), "host/%zz");
    }
}
