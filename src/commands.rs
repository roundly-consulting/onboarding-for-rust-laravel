//! The `onboarding:list` console command.

use laravel::console::{Console, command};

use crate::onboarding;

/// List the registered onboarding flows, or inspect one flow's steps.
#[command("onboarding:list")]
pub async fn list(
    /// Inspect a single flow by its key.
    key: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let api = onboarding().await?;

    if let Some(key) = key {
        let Some(flow) = api.find(&key) else {
            console.error(format!("No onboarding flow registered under [{key}]."));
            return Ok(1);
        };
        let flow = api.bind(&flow, None).await?;
        let rows: Vec<[String; 4]> = flow
            .steps()
            .into_iter()
            .map(|step| {
                [
                    step.key(),
                    step.resolved_title().unwrap_or_else(|| "—".to_owned()),
                    yes_no(step.is_optional()),
                    yes_no(step.is_completed()),
                ]
            })
            .collect();
        console.table(["Key", "Title", "Optional", "Completed"], rows);
        return Ok(0);
    }

    let flows = api.all();
    if flows.is_empty() {
        console.info("No onboarding flows are registered.");
        return Ok(0);
    }

    let mut rows: Vec<[String; 4]> = Vec::with_capacity(flows.len());
    for (key, flow) in flows {
        let bound = api.bind(&flow, None).await?;
        rows.push([
            key,
            flow.title.clone().unwrap_or_else(|| "—".to_owned()),
            bound.count().to_string(),
            format!("{:.2}%", bound.percentage_completed()),
        ]);
    }
    console.table(["Key", "Title", "Steps", "Percentage"], rows);
    Ok(0)
}

fn yes_no(flag: bool) -> String {
    if flag { "yes" } else { "no" }.to_owned()
}
