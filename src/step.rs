//! One onboarding step (PHP `Step`).

use std::fmt;
use std::future::{Future, ready};
use std::pin::Pin;
use std::sync::Arc;

use laravel::http::Request;
use laravel::routing::RouteHandler;
use laravel::str::Str;
use package_toolkit_for_rust_laravel::translation;
use serde_json::Value;

use crate::subject::{self, Subject};

/// A boxed future, as predicates return it.
pub(crate) type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A completion or exclusion check over the subject.
pub(crate) type Predicate = Arc<dyn Fn(Option<&Subject>) -> BoxFuture<bool> + Send + Sync>;

/// Builds a route's URL from its parameters.
type UrlBuilder = Arc<dyn Fn(Vec<(String, String)>) -> laravel::Result<String> + Send + Sync>;

/// Route parameters computed from the subject.
type DynamicParameters = Arc<dyn Fn(Option<&Subject>) -> Vec<(String, String)> + Send + Sync>;

/// The named-route target of a step: its handler, and the parameters to fill.
#[derive(Clone)]
pub(crate) struct RouteTarget {
    handler: &'static str,
    url: UrlBuilder,
    is_current: Arc<dyn Fn(&Request) -> bool + Send + Sync>,
    parameters: RouteParameters,
}

#[derive(Clone)]
enum RouteParameters {
    Fixed(Vec<(String, String)>),
    Dynamic(DynamicParameters),
}

impl RouteTarget {
    fn new<H, T>(handler: H, parameters: RouteParameters) -> Self
    where
        H: RouteHandler<T> + Clone + Send + Sync,
        T: 'static,
    {
        let for_url = handler.clone();
        Self {
            handler: std::any::type_name::<H>(),
            url: Arc::new(move |parameters| laravel::url::route(for_url.clone(), parameters)),
            is_current: Arc::new(move |request| request.route_is(handler.clone())),
            parameters,
        }
    }

    /// The route's URL for the subject.
    pub(crate) fn url(&self, subject: Option<&Subject>) -> laravel::Result<String> {
        (self.url)(self.parameters(subject))
    }

    /// Whether `request` is on this route.
    pub(crate) fn is_current(&self, request: &Request) -> bool {
        (self.is_current)(request)
    }

    /// Whether the application mounts the route's handler (PHP `Route::has`): a step whose
    /// route isn't mounted falls back to its url or action, as PHP's does.
    pub(crate) fn is_mounted(&self, subject: Option<&Subject>) -> bool {
        self.url(subject).err().is_none_or(|error| !is_unmounted(&error))
    }

    fn parameters(&self, subject: Option<&Subject>) -> Vec<(String, String)> {
        match &self.parameters {
            RouteParameters::Fixed(parameters) => parameters.clone(),
            RouteParameters::Dynamic(parameters) => parameters(subject),
        }
    }
}

/// Whether a route URL failed because no route uses the handler.
pub(crate) fn is_unmounted(error: &laravel::Error) -> bool {
    error.to_string().contains("doesn't handle any route")
}

/// One step of a flow: copy, a target, and when it is complete or excluded for a subject.
///
/// Steps are built fluently; the setters consume and return the step:
///
/// ```
/// use onboarding_for_rust_laravel::Step;
///
/// let step = Step::new("Upload a photo")
///     .key("photo")
///     .cta("Upload now")
///     .url("/profile/photo")
///     .group("profile")
///     .complete_when_filled("avatar_path");
/// assert_eq!(step.step_key(), "photo");
/// ```
///
/// A step without a completion check is complete; one without an exclusion check is never
/// excluded. Every check receives the subject the flow is read for, or `None`.
#[derive(Clone)]
pub struct Step {
    /// The title (or a translation key).
    pub title: Option<String>,
    /// The call to action (or a translation key).
    pub cta: Option<String>,
    /// A free-form action. A value starting with `http://`, `https://` or `/` is also a
    /// redirect target.
    pub action: Option<String>,
    /// Free-form data for the UI (a JSON list or object).
    pub meta: Value,
    /// The stable key; the title's slug when unset.
    pub key: Option<String>,
    /// Whether the step is optional (it never blocks completion).
    pub optional: bool,
    /// The position; steps sort by it when any step has one.
    pub order: Option<i64>,
    /// The section the step belongs to.
    pub group: Option<String>,
    /// The URL or path the middleware redirects to.
    pub url: Option<String>,
    /// Translate the copy (`Some(true)`), never (`Some(false)`), or when it looks like a key
    /// that has a line (`None`, the default).
    pub translatable: Option<bool>,
    /// Whether a subject may dismiss the step (only optional steps are dismissed away).
    pub dismissible: bool,
    complete: Option<Predicate>,
    exclude: Option<Predicate>,
    route: Option<RouteTarget>,
}

impl Default for Step {
    fn default() -> Self {
        Self {
            title: None,
            cta: None,
            action: None,
            meta: Value::Array(Vec::new()),
            key: None,
            optional: false,
            order: None,
            group: None,
            url: None,
            translatable: None,
            dismissible: false,
            complete: None,
            exclude: None,
            route: None,
        }
    }
}

impl fmt::Debug for Step {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Step")
            .field("key", &self.step_key())
            .field("title", &self.title)
            .field("optional", &self.optional)
            .field("order", &self.order)
            .field("group", &self.group)
            .field("route", &self.route.as_ref().map(|route| route.handler))
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl Step {
    /// A step with a title (PHP `Step::make($title)`).
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            ..Self::default()
        }
    }

    /// Sets the title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the call to action.
    #[must_use]
    pub fn cta(mut self, cta: impl Into<String>) -> Self {
        self.cta = Some(cta.into());
        self
    }

    /// Sets the free-form action.
    #[must_use]
    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Sets the free-form UI data.
    #[must_use]
    pub fn meta(mut self, meta: Value) -> Self {
        self.meta = meta;
        self
    }

    /// Sets the stable key.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the position.
    #[must_use]
    pub fn order(mut self, order: i64) -> Self {
        self.order = Some(order);
        self
    }

    /// Puts the step in a section.
    #[must_use]
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Marks the step optional.
    #[must_use]
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// Marks the step required (the default).
    #[must_use]
    pub fn required(mut self) -> Self {
        self.optional = false;
        self
    }

    /// Forces translation of the title and CTA (`true`) or raw copy (`false`).
    #[must_use]
    pub fn translatable(mut self, translatable: bool) -> Self {
        self.translatable = Some(translatable);
        self
    }

    /// Lets a subject dismiss the step. Only an optional step is dismissed away, and only when
    /// a store is configured.
    #[must_use]
    pub fn dismissible(mut self) -> Self {
        self.dismissible = true;
        self
    }

    /// Sets the URL or path the middleware redirects to.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Sets the route the middleware redirects to: its handler and named parameters
    /// (PHP `route($name, $parameters)`). Laravel Rust links to routes by handler.
    ///
    /// ```ignore
    /// Step::new("Pick a team").route(teams::show, [("team", "5")])
    /// ```
    #[must_use]
    pub fn route<H, T, K, V>(mut self, handler: H, parameters: impl IntoIterator<Item = (K, V)>) -> Self
    where
        H: RouteHandler<T> + Clone + Send + Sync,
        T: 'static,
        K: Into<String>,
        V: Into<String>,
    {
        let parameters = parameters
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .collect();
        self.route = Some(RouteTarget::new(handler, RouteParameters::Fixed(parameters)));
        self
    }

    /// Sets the route with parameters computed from the subject (PHP's closure parameters).
    ///
    /// ```ignore
    /// Step::new("Team").route_with(teams::show, |user: Option<&User>| {
    ///     vec![("team".to_owned(), user.map(|user| user.team_id.to_string()).unwrap_or_default())]
    /// })
    /// ```
    #[must_use]
    pub fn route_with<H, T, U, F>(mut self, handler: H, parameters: F) -> Self
    where
        H: RouteHandler<T> + Clone + Send + Sync,
        T: 'static,
        U: 'static,
        F: Fn(Option<&U>) -> Vec<(String, String)> + Send + Sync + 'static,
    {
        let parameters: DynamicParameters = Arc::new(move |subject| parameters(subject::view::<U>(subject)));
        self.route = Some(RouteTarget::new(handler, RouteParameters::Dynamic(parameters)));
        self
    }

    /// Completes the step when `check` says so. `check` receives the subject as `U` (`None`
    /// without a subject, or for a subject of another type); take `Option<&Subject>` to see
    /// any subject.
    ///
    /// ```
    /// use onboarding_for_rust_laravel::{Step, Subject};
    ///
    /// let step = Step::new("Welcome").complete_if(|_: Option<&Subject>| true);
    /// ```
    #[must_use]
    pub fn complete_if<U, F>(mut self, check: F) -> Self
    where
        U: 'static,
        F: Fn(Option<&U>) -> bool + Send + Sync + 'static,
    {
        self.complete = Some(sync_predicate(check));
        self
    }

    /// Alias of [`complete_if`](Self::complete_if).
    #[must_use]
    pub fn complete_when<U, F>(self, check: F) -> Self
    where
        U: 'static,
        F: Fn(Option<&U>) -> bool + Send + Sync + 'static,
    {
        self.complete_if(check)
    }

    /// Completes the step when an async check says so, for checks that query (Laravel Rust has
    /// no lazy loading). The check gets its own copy of the subject.
    ///
    /// ```ignore
    /// Step::new("Join a team").complete_if_async(|user: Option<User>| async move {
    ///     match user {
    ///         Some(user) => Membership::query().filter(Membership::user_id.eq(user.id)).exists().await.unwrap_or(false),
    ///         None => false,
    ///     }
    /// })
    /// ```
    #[must_use]
    pub fn complete_if_async<U, F, Fut>(mut self, check: F) -> Self
    where
        U: Clone + Send + 'static,
        F: Fn(Option<U>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.complete = Some(async_predicate(check));
        self
    }

    /// Completes the step when the subject's attribute (a dot path) is filled.
    #[must_use]
    pub fn complete_when_filled(mut self, attribute: impl Into<String>) -> Self {
        self.complete = Some(attribute_predicate(attribute.into(), subject::filled));
        self
    }

    /// Completes the step when the subject's attribute is truthy (PHP's `(bool)` cast).
    #[must_use]
    pub fn complete_when_true(mut self, attribute: impl Into<String>) -> Self {
        self.complete = Some(attribute_predicate(attribute.into(), subject::truthy));
        self
    }

    /// Completes the step when the subject's relation (a loaded field) holds a value: a model,
    /// a non-empty list, anything but `null`.
    #[must_use]
    pub fn complete_when_has(mut self, relation: impl Into<String>) -> Self {
        self.complete = Some(attribute_predicate(relation.into(), subject::has_value));
        self
    }

    /// Excludes the step (it disappears from the flow) when `check` says so.
    #[must_use]
    pub fn exclude_if<U, F>(mut self, check: F) -> Self
    where
        U: 'static,
        F: Fn(Option<&U>) -> bool + Send + Sync + 'static,
    {
        self.exclude = Some(sync_predicate(check));
        self
    }

    /// Alias of [`exclude_if`](Self::exclude_if).
    #[must_use]
    pub fn exclude_when<U, F>(self, check: F) -> Self
    where
        U: 'static,
        F: Fn(Option<&U>) -> bool + Send + Sync + 'static,
    {
        self.exclude_if(check)
    }

    /// Excludes the step when an async check says so.
    #[must_use]
    pub fn exclude_if_async<U, F, Fut>(mut self, check: F) -> Self
    where
        U: Clone + Send + 'static,
        F: Fn(Option<U>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.exclude = Some(async_predicate(check));
        self
    }

    /// Excludes the step when the subject's attribute is filled.
    #[must_use]
    pub fn exclude_when_filled(mut self, attribute: impl Into<String>) -> Self {
        self.exclude = Some(attribute_predicate(attribute.into(), subject::filled));
        self
    }

    /// Excludes the step when the subject's attribute is truthy.
    #[must_use]
    pub fn exclude_when_true(mut self, attribute: impl Into<String>) -> Self {
        self.exclude = Some(attribute_predicate(attribute.into(), subject::truthy));
        self
    }

    /// Excludes the step when the subject's relation holds a value.
    #[must_use]
    pub fn exclude_when_has(mut self, relation: impl Into<String>) -> Self {
        self.exclude = Some(attribute_predicate(relation.into(), subject::has_value));
        self
    }

    /// The stable key: the explicit one, else the title's slug (PHP `Str::slug`), else `""`.
    pub fn step_key(&self) -> String {
        match &self.key {
            Some(key) => key.clone(),
            None => slug(self.title.as_deref().unwrap_or_default()),
        }
    }

    /// Whether the step is optional.
    pub fn is_optional(&self) -> bool {
        self.optional
    }

    /// Whether the step is required.
    pub fn is_required(&self) -> bool {
        !self.optional
    }

    /// Whether the step is dismissible.
    pub fn is_dismissible(&self) -> bool {
        self.dismissible
    }

    /// The section name.
    pub fn group_name(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// Whether the step has a route target.
    pub fn has_route(&self) -> bool {
        self.route.is_some()
    }

    /// The title, translation keys resolved.
    pub fn resolved_title(&self) -> Option<String> {
        self.resolve_copy(self.title.as_deref())
    }

    /// The call to action, translation keys resolved.
    pub fn resolved_cta(&self) -> Option<String> {
        self.resolve_copy(self.cta.as_deref())
    }

    /// Whether the step is complete for `subject`.
    pub async fn is_completed_for(&self, subject: Option<&Subject>) -> bool {
        match &self.complete {
            Some(check) => check(subject).await,
            None => true,
        }
    }

    /// Whether the step is excluded for `subject`.
    pub async fn is_excluded_for(&self, subject: Option<&Subject>) -> bool {
        match &self.exclude {
            Some(check) => check(subject).await,
            None => false,
        }
    }

    pub(crate) fn route_target(&self) -> Option<&RouteTarget> {
        self.route.as_ref()
    }

    fn resolve_copy(&self, value: Option<&str>) -> Option<String> {
        let value = value?;
        let translate = match self.translatable {
            Some(translate) => translate,
            None => (value.contains('.') || value.contains("::")) && translation::has(value),
        };
        Some(if translate {
            translation::trans(value)
        } else {
            value.to_owned()
        })
    }
}

fn sync_predicate<U, F>(check: F) -> Predicate
where
    U: 'static,
    F: Fn(Option<&U>) -> bool + Send + Sync + 'static,
{
    Arc::new(move |subject| {
        let outcome = check(subject::view::<U>(subject));
        Box::pin(ready(outcome))
    })
}

fn async_predicate<U, F, Fut>(check: F) -> Predicate
where
    U: Clone + Send + 'static,
    F: Fn(Option<U>) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = bool> + Send + 'static,
{
    Arc::new(move |subject| Box::pin(check(subject::view::<U>(subject).cloned())))
}

fn attribute_predicate(path: String, rule: fn(Option<&Value>) -> bool) -> Predicate {
    Arc::new(move |subject| {
        let outcome = subject.is_some_and(|subject| rule(subject.get(&path)));
        Box::pin(ready(outcome))
    })
}

/// Laravel's `Str::slug($title)`: transliterated (`en`), `_` and `-` runs as `-`, `@` as `at`,
/// lowercased, stripped to letters, digits, `-` and whitespace, then whitespace and `-` runs as
/// one `-`, trimmed.
pub(crate) fn slug(title: &str) -> String {
    let ascii = title.ascii();

    let mut flipped = String::with_capacity(ascii.len());
    let mut in_run = false;
    for character in ascii.chars() {
        if character == '_' {
            if !in_run {
                flipped.push('-');
            }
            in_run = true;
        } else {
            flipped.push(character);
            in_run = false;
        }
    }

    let lowered = flipped.replace('@', "-at-").to_lowercase();
    let kept: String = lowered
        .chars()
        .filter(|character| *character == '-' || character.is_alphanumeric() || is_space(*character))
        .collect();

    let mut slug = String::with_capacity(kept.len());
    let mut in_separator = false;
    for character in kept.chars() {
        if character == '-' || is_space(character) {
            if !in_separator {
                slug.push('-');
            }
            in_separator = true;
        } else {
            slug.push(character);
            in_separator = false;
        }
    }
    slug.trim_matches('-').to_owned()
}

/// PCRE's `\s`.
fn is_space(character: char) -> bool {
    character.is_whitespace()
}
