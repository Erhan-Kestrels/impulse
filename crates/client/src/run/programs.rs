//! What runs on this PC when a game was not found: for the log, and for the user to choose from.

use std::{collections::HashSet, env, path::PathBuf, time::Duration};

use blocking::unblock;
use model::{Failure, FailureKind, Rule, Target, file_in, normalize_folder};

use super::{Site, rule};

/// Why no game came `within`: the log gets what runs in its place, the user whether it runs but is closed to us.
pub(super) async fn absent(rule: Rule, kind: FailureKind, within: Duration) -> Failure {
    let (image, folder) = (rule.target.image.clone(), rule.location.clone());
    let near = unblock(move || agent::nearby(&rule)).await.unwrap_or_else(|e| {
        log::warn!("cannot look for what runs: {e:#}");
        agent::Nearby::default()
    });
    let list = |paths: &[PathBuf]| paths.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(", ");
    let (image, open, closed) = (image.as_deref().unwrap_or("any program"), list(&near.open), list(&near.closed));
    log::info!("looked for {image} in {}; running there: [{open}]; closed to us: [{closed}]", folder.display());
    if near.closed.is_empty() {
        Failure { detail: format!("the game did not start in {} s", within.as_secs()), ..Failure::new(kind) }
    } else {
        Failure { detail: format!("cannot open {closed}"), ..Failure::new(FailureKind::Protected) }
    }
}

/// The file names of the programs `site`'s trainers may attach to, its install's first (blocking). Windows' own are left
/// out.
pub fn programs(site: &Site) -> Vec<String> {
    let anything = Site { process: None, ..site.clone() };
    let near = agent::nearby(&rule(&Target::default(), &anything)).unwrap_or_default().open;
    let windows = PathBuf::from(env::var_os("SystemRoot").unwrap_or_default());
    let shown = agent::windows().into_iter().map(|process| process.path);
    let mut seen = HashSet::new();
    let names = near.into_iter().chain(shown).filter(|path| file_in(&windows, &normalize_folder(path)).is_none());
    let names = names.filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
    names.filter(|name| seen.insert(name.to_lowercase())).collect()
}
