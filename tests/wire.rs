//! The wire format matches the PHP twin's contract fixture byte for byte (as JSON values).

mod common;

use onboarding_for_rust_laravel::{Flow, Step, Subject};
use serde_json::{Value, json};

fn always(_: Option<&Subject>) -> bool {
    true
}

fn never(_: Option<&Subject>) -> bool {
    false
}

#[tokio::test]
async fn the_wire_matches_the_php_contract() -> laravel::Result<()> {
    let flow = Flow::titled("Profile setup")
        .of([
            Step::new("Upload a photo")
                .key("photo")
                .cta("Upload now")
                .action("/profile/photo")
                .group("profile")
                .meta(json!({"icon": "camera", "weight": 2}))
                .complete_if(always),
            Step::new("Verify your e-mail").group("profile").complete_if(never),
            Step::new("Add a card")
                .group("billing")
                .order(5)
                .meta(json!(["stripe"]))
                .complete_if(always),
            Step::new("Take the tour").optional().order(7).complete_if(never),
            Step::new("Hidden step").exclude_if(always),
        ])
        .bind(None)
        .await?;

    let completed = Flow::titled("Done")
        .of([
            Step::new("One").complete_if(always),
            Step::new("Two").optional().complete_if(never),
        ])
        .bind(None)
        .await?;

    let thirds = Flow::from(vec![
        Step::new("A").complete_if(always),
        Step::new("B").complete_if(always),
        Step::new("C").complete_if(never),
    ])
    .bind(None)
    .await?;

    let empty = Flow::new().bind(None).await?;

    let step = Flow::from(vec![
        Step::new("My Title")
            .cta("Complete Profile")
            .action("complete-profile")
            .meta(json!({"test": "yes"})),
    ])
    .bind(None)
    .await?;

    let titles = [
        "Upload A Photo",
        "Add a bio",
        "Nahrajte profilovú fotku",
        "Účet & nastavenia",
        "Step #1: verify e-mail!",
        "foo@bar_baz",
        "  Spaces   around  ",
        "Straße – Größe",
        "",
    ];

    let wire = json!({
        "flow": flow.to_data(),
        "sections": flow.sections(),
        "progress": {
            "count": flow.count(),
            "completed_count": flow.completed_count(),
            "position": flow.position(),
            "current_step_index": flow.current_step_index(),
            "percentage": number(flow.percentage_completed()),
            "required_percentage": number(flow.required_percentage_completed()),
            "is_started": flow.is_started(),
            "is_completed": flow.is_completed(),
        },
        "thirds": {
            "percentage": number(thirds.percentage_completed()),
            "required_percentage": number(thirds.required_percentage_completed()),
        },
        "completed_flow": completed.to_data(),
        "empty_flow": empty.to_data(),
        "step": step.all().first().map(onboarding_for_rust_laravel::BoundStep::to_data),
        "keys": titles
            .iter()
            .map(|title| json!({"title": title, "key": Step::new(*title).step_key()}))
            .collect::<Vec<_>>(),
    });

    testing_for_rust_laravel::goldens::assert_json_matches(common::DIR, "contract/wire.json", &wire);
    testing_for_rust_laravel::json::assert_no_class_names(&wire);
    Ok(())
}

/// A percentage as `json_encode` writes it.
fn number(value: f64) -> Value {
    serde_json::to_value(onboarding_for_rust_laravel::FlowData {
        title: None,
        percentage: value,
        next_step: None,
        current_step: None,
        is_completed: false,
        steps: Vec::new(),
    })
    .map_or_default(|data| data["percentage"].clone())
}
