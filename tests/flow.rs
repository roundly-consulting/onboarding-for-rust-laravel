//! Flows and steps read for a subject, outside an application (stateless).

use onboarding_for_rust_laravel::{BoundFlow, Flow, ModelRef, Step, Subject, UNGROUPED_SECTION};
use serde::Serialize;
use serde_json::json;

#[derive(Debug, Clone, Serialize)]
struct Profile {
    name: String,
    avatar: Option<String>,
    verified: bool,
    settings: serde_json::Value,
    teams: Vec<u32>,
}

fn profile() -> Profile {
    Profile {
        name: "Ada".into(),
        avatar: None,
        verified: true,
        settings: json!({"theme": {"dark": "yes"}, "blank": "  "}),
        teams: vec![],
    }
}

fn subject(profile: Profile) -> Subject {
    Subject::new(ModelRef::new("profile", 1_i64), profile)
}

fn done(done: bool) -> impl Fn(Option<&Subject>) -> bool + Send + Sync + 'static {
    move |_| done
}

fn keys(flow: &BoundFlow) -> Vec<String> {
    flow.steps()
        .into_iter()
        .map(onboarding_for_rust_laravel::BoundStep::key)
        .collect()
}

async fn bind(flow: Flow) -> laravel::Result<BoundFlow> {
    flow.bind(None).await
}

#[tokio::test]
async fn steps_sort_by_order_when_any_step_has_one() -> laravel::Result<()> {
    let flow = bind(Flow::new().of([
        Step::new("C").order(3),
        Step::new("None"),
        Step::new("A").order(1),
        Step::new("B").order(1),
    ]))
    .await?;
    assert_eq!(keys(&flow), ["a", "b", "c", "none"]);

    let flow = bind(Flow::new().of([Step::new("Z"), Step::new("Y")])).await?;
    assert_eq!(keys(&flow), ["z", "y"]);
    Ok(())
}

#[tokio::test]
async fn a_flow_is_built_fluently() -> laravel::Result<()> {
    let flow = Flow::new()
        .title("Welcome")
        .step(Step::new("First"))
        .step(Step::new("Second").title("Renamed"));
    assert_eq!(flow.title.as_deref(), Some("Welcome"));
    assert_eq!(flow.ordered().len(), 2);
    let bound = bind(flow).await?;
    assert_eq!(bound.title(), Some("Welcome"));
    assert_eq!(keys(&bound), ["first", "renamed"]);
    assert!(bound.subject().is_none());
    assert!(bound.store().is_none());
    assert_eq!(bound.flow().steps.len(), 2);
    assert!(format!("{bound:?}").contains("Welcome"));
    Ok(())
}

#[tokio::test]
async fn completion_counts_progress_and_position() -> laravel::Result<()> {
    let flow = bind(Flow::new().of([
        Step::new("One").complete_if(done(true)),
        Step::new("Two").complete_if(done(false)),
        Step::new("Three").complete_if(done(false)),
    ]))
    .await?;
    assert_eq!(flow.count(), 3);
    assert_eq!(flow.completed_count(), 1);
    assert_eq!(flow.position(), 2);
    assert_eq!(flow.current_step_index(), Some(1));
    assert_eq!(
        flow.current_step()
            .map(onboarding_for_rust_laravel::BoundStep::key)
            .as_deref(),
        Some("two")
    );
    assert!(flow.is_started());
    assert!(flow.is_in_progress());
    assert!(!flow.is_completed());
    assert!((flow.percentage_completed() - 33.33).abs() < f64::EPSILON);
    assert!(!flow.is_empty());

    let finished = bind(Flow::new().of([Step::new("One"), Step::new("Two")])).await?;
    assert!(finished.is_completed());
    assert_eq!(finished.position(), 2);
    assert_eq!(finished.current_step_index(), None);
    assert!(finished.current_step().is_none());
    assert!(finished.redirect_target().is_none());
    assert!(finished.redirect_to_current_step().is_none());
    Ok(())
}

#[tokio::test]
async fn an_empty_flow_is_complete_and_not_started() -> laravel::Result<()> {
    let flow = bind(Flow::new()).await?;
    assert!(flow.is_empty());
    assert!(flow.is_completed());
    assert!(!flow.is_started());
    assert_eq!(flow.position(), 1);
    assert!((flow.percentage_completed() - 100.0).abs() < f64::EPSILON);
    assert!((flow.required_percentage_completed() - 100.0).abs() < f64::EPSILON);
    Ok(())
}

#[tokio::test]
async fn optional_steps_never_block_completion() -> laravel::Result<()> {
    let flow = bind(Flow::new().of([
        Step::new("Required").complete_if(done(true)),
        Step::new("Extra").optional().complete_if(done(false)),
    ]))
    .await?;
    assert!(flow.is_completed());
    assert!((flow.percentage_completed() - 50.0).abs() < f64::EPSILON);
    assert!((flow.required_percentage_completed() - 100.0).abs() < f64::EPSILON);
    assert_eq!(flow.required_steps().len(), 1);
    assert_eq!(flow.optional_steps().len(), 1);

    let blocked = bind(Flow::new().of([
        Step::new("Required").required().complete_if(done(false)),
        Step::new("Extra").optional().complete_if(done(true)),
    ]))
    .await?;
    assert!(!blocked.is_completed());

    let only_optional = bind(Flow::new().of([Step::new("Extra").optional().complete_if(done(false))])).await?;
    assert!(only_optional.is_completed());
    Ok(())
}

#[tokio::test]
async fn excluded_steps_leave_the_flow() -> laravel::Result<()> {
    let flow = bind(Flow::new().of([
        Step::new("Shown").complete_if(done(true)),
        Step::new("Hidden").complete_if(done(false)).exclude_when(done(true)),
    ]))
    .await?;
    assert_eq!(keys(&flow), ["shown"]);
    assert!(flow.is_completed());
    assert_eq!(flow.all().len(), 2);
    assert!(flow.all()[1].is_excluded());
    assert!(!flow.has_step("hidden"));
    assert!(flow.has_step("shown"));
    assert!(
        flow.step("shown")
            .is_some_and(|step| step.is_completed() && !step.is_dismissed())
    );
    Ok(())
}

#[tokio::test]
async fn sections_group_steps_with_their_own_progress() -> laravel::Result<()> {
    let flow = bind(Flow::new().of([
        Step::new("Photo").group("profile").complete_if(done(true)),
        Step::new("Bio").group("profile").optional().complete_if(done(false)),
        Step::new("Card").group("billing").complete_if(done(false)),
        Step::new("Loose").complete_if(done(true)),
        Step::new("Gone").group("hidden").exclude_if(done(true)),
    ]))
    .await?;
    let sections = flow.sections();
    let keys: Vec<&str> = sections.iter().map(|section| section.key.as_str()).collect();
    assert_eq!(keys, ["profile", "billing", UNGROUPED_SECTION]);

    let profile = flow.section("profile").unwrap_or_else(|| panic!("no profile section"));
    assert!(profile.is_completed, "the optional bio doesn't block the section");
    assert!((profile.percentage - 50.0).abs() < f64::EPSILON);
    assert_eq!(profile.title.as_deref(), Some("profile"));
    assert!(flow.section("billing").is_some_and(|section| !section.is_completed));
    assert!(flow.section("hidden").is_none());
    assert_eq!(flow.groups(), sections);
    Ok(())
}

#[tokio::test]
async fn step_keys_come_from_the_key_or_the_title() {
    assert_eq!(Step::new("Upload a photo").key("photo").step_key(), "photo");
    assert_eq!(Step::new("Upload A Photo").step_key(), "upload-a-photo");
    assert_eq!(Step::default().step_key(), "");
}

#[tokio::test]
async fn steps_hold_their_options() {
    let step = Step::new("Title")
        .cta("Go")
        .action("/go")
        .url("/elsewhere")
        .group("g")
        .order(4)
        .meta(json!({"a": 1}))
        .optional()
        .dismissible();
    assert_eq!(step.cta.as_deref(), Some("Go"));
    assert_eq!(step.action.as_deref(), Some("/go"));
    assert_eq!(step.url.as_deref(), Some("/elsewhere"));
    assert_eq!(step.group_name(), Some("g"));
    assert_eq!(step.order, Some(4));
    assert!(step.is_optional() && !step.is_required() && step.is_dismissible());
    assert!(!step.has_route());
    assert!(format!("{step:?}").contains("title"));
    assert!(Step::new("x").is_required());
    assert!(!Step::new("x").is_dismissible());
}

#[tokio::test]
async fn typed_checks_receive_the_subject() -> laravel::Result<()> {
    let ada = subject(profile());
    let flow = Flow::new()
        .of([
            Step::new("Named").complete_if(|profile: Option<&Profile>| profile.is_some_and(|p| p.name == "Ada")),
            Step::new("Wrong type").complete_if(|other: Option<&String>| other.is_some()),
            Step::new("Any").complete_when(|subject: Option<&Subject>| subject.is_some()),
        ])
        .bind(Some(&ada))
        .await?;
    let states: Vec<bool> = flow
        .all()
        .iter()
        .map(onboarding_for_rust_laravel::BoundStep::is_completed)
        .collect();
    assert_eq!(states, [true, false, true]);
    assert!(flow.subject().is_some_and(|subject| subject.is_same(&ada)));
    Ok(())
}

#[tokio::test]
async fn async_checks_receive_a_copy_of_the_subject() -> laravel::Result<()> {
    let ada = subject(profile());
    let flow = Flow::new()
        .of([
            Step::new("Async").complete_if_async(|profile: Option<Profile>| async move { profile.is_some() }),
            Step::new("Excluded").exclude_if_async(|profile: Option<Profile>| async move { profile.is_some() }),
        ])
        .bind(Some(&ada))
        .await?;
    assert_eq!(keys(&flow), ["async"]);
    assert!(flow.is_completed());
    Ok(())
}

#[tokio::test]
async fn declarative_helpers_read_the_subjects_attributes() -> laravel::Result<()> {
    let ada = subject(profile());
    let flow = Flow::new()
        .of([
            Step::new("Avatar").complete_when_filled("avatar"),
            Step::new("Name").complete_when_filled("name"),
            Step::new("Dark").complete_when_filled("settings.theme.dark"),
            Step::new("Blank").complete_when_filled("settings.blank"),
            Step::new("Verified").complete_when_true("verified"),
            Step::new("Missing").complete_when_true("missing"),
            Step::new("Teams").complete_when_has("teams"),
            Step::new("Settings").complete_when_has("settings"),
        ])
        .bind(Some(&ada))
        .await?;
    let states: Vec<(String, bool)> = flow
        .all()
        .iter()
        .map(|step| (step.key(), step.is_completed()))
        .collect();
    assert_eq!(
        states,
        [
            ("avatar".to_owned(), false),
            ("name".to_owned(), true),
            ("dark".to_owned(), true),
            ("blank".to_owned(), false),
            ("verified".to_owned(), true),
            ("missing".to_owned(), false),
            ("teams".to_owned(), false),
            ("settings".to_owned(), true),
        ]
    );

    let excluded = Flow::new()
        .of([
            Step::new("A").exclude_when_filled("name"),
            Step::new("B").exclude_when_true("verified"),
            Step::new("C").exclude_when_has("settings"),
            Step::new("D").exclude_when_has("teams"),
        ])
        .bind(Some(&ada))
        .await?;
    assert_eq!(keys(&excluded), ["d"]);

    let anonymous = Flow::new()
        .of([Step::new("Name").complete_when_filled("name")])
        .bind(None)
        .await?;
    assert!(!anonymous.is_completed(), "no subject: nothing is filled");
    Ok(())
}

#[tokio::test]
async fn copy_is_translated_only_when_it_has_a_line() {
    let raw = Step::new("Plain title").cta("profile.cta");
    assert_eq!(raw.resolved_title().as_deref(), Some("Plain title"));
    assert_eq!(raw.resolved_cta().as_deref(), Some("profile.cta"));
    assert_eq!(Step::default().resolved_title(), None);

    let forced_raw = Step::new("onboarding::steps.photo").translatable(false);
    assert_eq!(forced_raw.resolved_title().as_deref(), Some("onboarding::steps.photo"));

    let forced = Step::new("missing.key").translatable(true);
    assert_eq!(forced.resolved_title().as_deref(), Some("missing.key"));
}

#[tokio::test]
async fn redirect_targets_follow_url_then_a_path_like_action() -> laravel::Result<()> {
    let flow = bind(
        Flow::new().of([Step::new("Card")
            .url("/billing")
            .action("/ignored")
            .complete_if(done(false))]),
    )
    .await?;
    assert_eq!(flow.redirect_target().as_deref(), Some("/billing"));
    assert!(flow.redirect_to_current_step().is_some());

    let action = bind(
        Flow::new().of([Step::new("Card")
            .action("https://example.com/x")
            .complete_if(done(false))]),
    )
    .await?;
    assert_eq!(action.redirect_target().as_deref(), Some("https://example.com/x"));

    let free_form = bind(Flow::new().of([Step::new("Card").action("open-modal").complete_if(done(false))])).await?;
    assert_eq!(free_form.redirect_target(), None);
    Ok(())
}

#[tokio::test]
async fn a_bound_flow_reads_its_store_lazily() -> laravel::Result<()> {
    let mut flow = bind(Flow::new().of([Step::new("One")])).await?;
    assert!(!flow.is_dismissed("one").await?);
    assert_eq!(flow.completed_at("one").await?, None);
    flow.refresh().await?;
    assert!(flow.is_completed());
    Ok(())
}

#[tokio::test]
async fn step_data_serializes_like_php() -> laravel::Result<()> {
    let flow = bind(Flow::new().of([Step::new("One").meta(serde_json::Value::Null)])).await?;
    let data = flow.all()[0].to_data();
    let json = serde_json::to_value(&data).map_err(laravel::Error::from)?;
    assert_eq!(json["meta"], json!([]));
    assert_eq!(flow.all()[0].title(), Some("One"));
    assert_eq!(flow.all()[0].cta(), None);
    assert_eq!(flow.all()[0].action(), None);
    let round_trip: onboarding_for_rust_laravel::StepData =
        serde_json::from_value(json).map_err(laravel::Error::from)?;
    assert_eq!(round_trip.key, "one");
    Ok(())
}
