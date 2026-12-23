use blocking::unblock;
use model::{Failure, FailureKind, Launch, Live, Plan, Process};

use super::{Result, Site, Stage, rule, wait_for_rival};

/// Attach to the pinned process only. A join must never discover or launch a replacement.
pub async fn join(process: Process, site: Site, plan: Plan, mut stage: impl FnMut(Stage)) -> Result<Live> {
    if plan.launch == Launch::Required {
        return Err(Failure::new(FailureKind::Restart));
    }
    let rule = rule(&plan.target, &site);
    let build = site.matched.and_then(|matched| matched.build);
    stage(Stage::Preparing);
    let prepared = plan.runner.prepare().await?;
    wait_for_rival(plan.rival.as_ref(), &mut stage).await?;
    stage(Stage::WaitingForGame);
    agent::wait_pinned(&process, &rule).await?;
    let found = process.clone();
    if unblock(move || agent::needs_elevation(&found)).await {
        return Err(Failure::new(FailureKind::Elevation));
    }
    stage(Stage::Attaching);
    let trainer = prepared.attach(process.clone(), build).await?;
    agent::wait_pinned(&process, &rule).await?;
    Ok(trainer)
}
