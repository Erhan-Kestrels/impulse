//! The game source menu offers the launcher's install and an executable the user picked, and another record's trainer.

use std::{collections::HashSet, path::Path};

use launchers::Found;
use model::{Origin, Ref, SourceId, Text, normalize_folder};

use super::{Edition, Game, GameId, Support, edition::file};

/// What an entry of a game's source menu does.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// `true`: the install not in use. With an edition of it, by its file, where it has several.
    Use(bool, Option<String>),
    Pick,
    Forget,
    /// The programs its trainers may attach to beside it, never picked itself.
    Process,
    /// Another record's trainer, picked by name.
    Trainer,
    /// Back to its own record's trainer.
    OwnTrainer,
    /// A trainer from a file this source imports, as the game's.
    Import(SourceId),
    /// Takes the import in use off the game.
    Unimport,
    /// A list of the trainer's releases beside it, never picked itself.
    Version,
    /// The game's overlay modes beside it, never picked itself.
    Overlay,
    /// The game's hotkeys switch beside it, never picked itself.
    Hotkeys,
    /// Takes the game off the list, or puts it back.
    Hide,
}

/// What an entry of the menu says; the shell words it.
#[derive(Clone, Debug, PartialEq)]
pub enum Label {
    /// A launcher's install, by its store.
    Store(String),
    /// A picked executable, by its file name.
    Exe(String),
    Add,
    Change,
    Remove,
    Process,
    Trainer,
    OwnTrainer,
    /// The import kind's name.
    Import(Text),
    Unimport,
    Version,
    Overlay,
    Hotkeys,
    Hide,
}

/// The settings that remain available while a run holds the install.
pub const GAME_SETTINGS: [(Entry, Label); 3] =
    [(Entry::Overlay, Label::Overlay), (Entry::Hotkeys, Label::Hotkeys), (Entry::Hide, Label::Hide)];

/// The menu in two groups: the game's (the launcher's install first, then the picked executable, what to do with one, the
/// program to attach to, its settings), then the engine in use's: an importing engine's (`import`: its source and its kind's name) import and
/// removal of the one in use, else the trainer's choice and its release. The entry in use, and where the engine's
/// group starts.
pub fn entries(game: &Game, import: Option<&(SourceId, Text)>) -> (Vec<(Entry, Label)>, usize, usize) {
    let mut sources: Vec<(bool, &Found)> = [(false, game.install.as_ref()), (true, game.other.as_ref())]
        .into_iter()
        .filter_map(|(other, found)| Some((other, found?)))
        .collect();
    sources.sort_by_key(|(_, found)| found.install.origin.is_picked());
    let picked = sources.iter().any(|(_, found)| found.install.origin.is_picked());
    let mut entries: Vec<(Entry, Label)> = sources.into_iter().flat_map(|(other, found)| installs(game, other, found)).collect();
    let used = game.edition_used();
    let current =
        entries.iter().position(|(entry, _)| matches!(entry, Entry::Use(false, edition) if edition.is_none() || *edition == used));
    let current = current.unwrap_or_default();
    entries.push((Entry::Pick, if picked { Label::Change } else { Label::Add }));
    if picked {
        entries.push((Entry::Forget, Label::Remove));
    }
    entries.push((Entry::Process, Label::Process));
    entries.extend(GAME_SETTINGS);
    let engine = entries.len();
    let imported = game.trainer_from().is_some_and(|from| from.record.is_none());
    match import {
        Some((source, name)) => {
            entries.push((Entry::Import(source.clone()), Label::Import(name.clone())));
            if imported {
                entries.push((Entry::Unimport, Label::Unimport));
            }
        }
        None => {
            entries.push((Entry::Trainer, Label::Trainer));
            if game.trainer_from().is_some() {
                entries.push((Entry::OwnTrainer, Label::OwnTrainer));
            }
            if game.support != Support::NoTrainer {
                entries.push((Entry::Version, Label::Version));
            }
        }
    }
    (entries, current, engine)
}

/// `found`'s row, or one for each of its editions. A picked executable's says which file starts.
fn installs(game: &Game, other: bool, found: &Found) -> Vec<(Entry, Label)> {
    let label = |edition: Option<&Edition>| {
        let name = edition.map_or("", Edition::name);
        let label = |what: String| if name.is_empty() { what } else { format!("{what} {name}") };
        match &found.install.origin {
            Origin::Picked(exe) => {
                let own = edition.and_then(|edition| game.edition_exe(found, &edition.file)).map(|(exe, _)| exe);
                Label::Exe(label(own.as_ref().unwrap_or(exe).file_name().unwrap_or_default().to_string_lossy().into_owned()))
            }
            Origin::Launcher(own) => {
                let matched = edition.and_then(|edition| found.matches.iter().find(|matched| matched.record == edition.record.id));
                let launcher = matched.map_or_else(|| game.launcher(found), |matched| matched.via.as_ref());
                Label::Store(label(launchers::store_name(launcher.unwrap_or(own).store())))
            }
        }
    };
    let editions = game.editions(found);
    if editions.is_empty() {
        return vec![(Entry::Use(other, None), label(None))];
    }
    editions.iter().map(|edition| (Entry::Use(other, Some(edition.file.clone())), label(Some(edition)))).collect()
}

pub use launchers::shortcut;

/// The record a user who picks `exe` as `games[at]` means: the title's edition it runs.
pub fn edition<'a>(games: &'a [model::Game], at: usize, exe: &Path) -> &'a model::Game {
    launchers::edition(&games[at], games, exe)
}

/// The game `exe` is when added as `games[at]`: one for all the title's editions in its folder, whichever is added, so it
/// keeps its state.
pub fn added(games: &[model::Game], at: usize, exe: &Path) -> GameId {
    let record = edition(games, at, exe);
    let path = normalize_folder(exe);
    let first = file(record).and_then(|own| {
        let folder = path.strip_suffix(&own).filter(|folder| folder.ends_with('\\'))?;
        let others = games.iter().filter(|other| launchers::apart(record, other)).filter_map(file);
        Some(GameId::exe(Path::new(&format!("{folder}{}", others.chain([own.clone()]).min()?))))
    });
    first.unwrap_or_else(|| GameId::exe(exe))
}

/// The install of `exe`, picked by the user for `record`: read as the edition it runs (blocking).
pub fn pick(record: Option<&model::Game>, all: &[model::Game], exe: &Path) -> Option<Found> {
    launchers::install(record.map(|record| launchers::edition(record, all, exe)), all, exe)
}

/// The name `exe` takes as a game of its own, by the rows' rule (blocking: it reads the folder).
pub fn own_name(exe: &Path) -> String {
    super::facts::name(None, launchers::install(None, &[], exe).as_ref().map(|found| &found.install))
}

/// The catalog games that keep their executable where `exe` is, by index; of a title's editions there, the one it runs
/// (blocking).
pub fn owners(games: &[model::Game], exe: &Path) -> Vec<usize> {
    let held: Vec<&model::Game> = launchers::owners(games, exe).into_iter().map(|(game, _)| game).collect();
    let owners: HashSet<&Ref> =
        held.iter().filter(|game| launchers::edition(game, held.iter().copied(), exe).id == game.id).map(|game| &game.id).collect();
    (0..games.len()).filter(|&at| owners.contains(&games[at].id)).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use launchers::Found;
    use model::{Origin, Ref, SourceId, StoreId};

    use super::{super::Game, Entry, GAME_SETTINGS, Label, entries};
    use crate::library::{Choice, GameId, Support, Tab};

    fn id() -> Ref {
        Ref::parse("s:g").unwrap()
    }

    fn install(origin: Origin) -> Found {
        crate::library::tests::found(origin, "", &[(&id(), None)])
    }

    fn record() -> model::Game {
        model::Game {
            id: id(),
            title_id: String::new(),
            name: "G".into(),
            edition: None,
            terms: Vec::new(),
            store_ids: Vec::new(),
            exe: None,
            purchase: Vec::new(),
            standalone: Vec::new(),
            package_apps: Vec::new(),
            cover: None,
            thumbnail: None,
            maps: Vec::new(),
            trainer: None,
        }
    }

    fn game(install: Found, other: Option<Found>) -> Game {
        Game {
            id: GameId::record(&id()),
            name: "G".into(),
            search: "g".into(),
            store: None,
            support: Support::NoTrainer,
            mods: 0,
            stamp: Default::default(),
            hero: None,
            spare: None,
            thumbnail: None,
            record: Some(Arc::new(record())),
            engine: None,
            tabs: Vec::new(),
            releases: Vec::new(),
            parts: Vec::new(),
            picked: None,
            process: None,
            install: Some(install),
            other,
            page: None,
            stores: Vec::new(),
        }
    }

    #[test]
    fn the_launcher_comes_first_and_a_picked_exe_can_be_changed_or_removed() {
        let steam = install(Origin::Launcher(StoreId::parse("steam:1").unwrap()));
        let exe = install(Origin::Picked(r"C:\g\game.exe".into()));
        let (only, current, engine) = entries(&game(steam.clone(), None), None);
        let store = (Entry::Use(false, None), Label::Store("STEAM".into()));
        let [overlay, hotkeys, hide] = GAME_SETTINGS;
        assert_eq!(
            (only, current, engine),
            (
                vec![
                    store,
                    (Entry::Pick, Label::Add),
                    (Entry::Process, Label::Process),
                    overlay,
                    hotkeys,
                    hide,
                    (Entry::Trainer, Label::Trainer)
                ],
                0,
                6
            )
        );
        let (both, current, _) = entries(&game(exe, Some(steam)), None);
        assert_eq!(current, 1);
        assert_eq!(
            both,
            [
                (Entry::Use(true, None), Label::Store("STEAM".into())),
                (Entry::Use(false, None), Label::Exe("game.exe".into())),
                (Entry::Pick, Label::Change),
                (Entry::Forget, Label::Remove),
                (Entry::Process, Label::Process),
                (Entry::Overlay, Label::Overlay),
                (Entry::Hotkeys, Label::Hotkeys),
                (Entry::Hide, Label::Hide),
                (Entry::Trainer, Label::Trainer)
            ]
        );
    }

    /// A gog game on the trainer of `record`, else an import.
    fn using(record: Option<&str>) -> Game {
        let engine = model::EngineId::new("e").unwrap();
        let offer = model::Offer {
            id: Ref::parse("t:1").unwrap(),
            engine: engine.clone(),
            cheats: 1,
            builds: None,
            revision: None,
            retired: false,
        };
        let from = Choice { offer, name: "T".into(), record: record.map(|record| Ref::parse(record).unwrap()) };
        let tabs = vec![Tab { engine: engine.clone(), current: Some(from), kept: Vec::new() }];
        Game { engine: Some(engine), tabs, ..game(install(Origin::Launcher(StoreId::parse("gog:1").unwrap())), None) }
    }

    #[test]
    fn a_game_on_another_records_trainer_can_go_back_to_its_own() {
        assert_eq!(entries(&using(Some("t:2")), None).0.last(), Some(&(Entry::OwnTrainer, Label::OwnTrainer)));
    }

    #[test]
    fn an_importing_engine_offers_its_import_and_the_removal_of_the_one_in_use_and_no_releases() {
        let imported = Game { support: Support::NotChecked, ..using(None) };
        let tables = SourceId::new("tables").unwrap();
        let kind = (tables.clone(), model::Text::Plain("Table".into()));
        let (all, _, engine) = entries(&imported, Some(&kind));
        let tail: Vec<Entry> = all.into_iter().skip(engine).map(|(entry, _)| entry).collect();
        assert_eq!(tail, [Entry::Import(tables), Entry::Unimport]);
    }

    #[test]
    fn a_game_with_a_trainer_ends_the_menu_with_its_releases() {
        let mut ready = game(install(Origin::Launcher(StoreId::parse("gog:1").unwrap())), None);
        assert!(entries(&ready, None).0.iter().all(|(entry, _)| *entry != Entry::Version));
        ready.support = Support::Ready;
        assert_eq!(entries(&ready, None).0.last(), Some(&(Entry::Version, Label::Version)));
    }
}
