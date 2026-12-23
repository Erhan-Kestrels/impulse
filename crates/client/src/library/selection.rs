//! The trainer each game uses (`selection.json`): the engine in use and each engine's choice, kept apart so going back
//! to one restores it, with the ones each replaced kept besides until removed. A game whose install holds several
//! editions (`super::edition`) has its choices per edition once the user picked one.

mod slot;

use std::{collections::BTreeMap, iter};

use model::{EngineId, Ref};
use serde::{Deserialize, Serialize};

use super::{Choice, GameId, Links};
use crate::storage::{Paths, Stored};
use slot::{Slot, Was};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    games: BTreeMap<GameId, Selection>,
}

#[derive(Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Selection {
    /// The engine in use; `None`: the one of the game's own trainer.
    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<String>,
    /// All its choices until an edition is picked, then those of `first`.
    #[serde(flatten)]
    own: Slot,
    /// The edition the user picked, by its file in the install.
    #[serde(skip_serializing_if = "Option::is_none")]
    edition: Option<String>,
    /// The one in use before the user picked any.
    #[serde(skip_serializing_if = "Option::is_none")]
    first: Option<String>,
    /// The other editions' choices, by file.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    editions: BTreeMap<String, Slot>,
}

impl Selection {
    /// `edition`'s choices; `None` with none picked.
    fn slot_mut(&mut self, edition: Option<&str>) -> &mut Slot {
        match edition.filter(|_| self.first.as_deref() != edition) {
            Some(edition) => self.editions.entry(edition.into()).or_default(),
            None => &mut self.own,
        }
    }

    fn slots(&self) -> impl Iterator<Item = (Option<&str>, &Slot)> {
        iter::once((self.first.as_deref(), &self.own)).chain(self.editions.iter().map(|(edition, slot)| (Some(edition.as_str()), slot)))
    }

    fn slots_mut(&mut self) -> impl Iterator<Item = (Option<&str>, &mut Slot)> {
        iter::once((self.first.as_deref(), &mut self.own))
            .chain(self.editions.iter_mut().map(|(edition, slot)| (Some(edition.as_str()), slot)))
    }

    /// Drops the editions left with no choice; `false` with nothing left to keep.
    fn tidied(&mut self) -> bool {
        self.editions.retain(|_, slot| *slot != Slot::default());
        *self != Self::default()
    }

    /// Takes `other`'s engine in use when this one has none chosen, and the choices of each slot it has none for.
    fn absorb(&mut self, mut other: Selection) {
        if self.active.is_none() && self.own.legacy.is_none() {
            self.active = other.active;
        } else {
            other.own.legacy = None;
        }
        // Another edition in use would leave this one's choices unused.
        if self.edition.is_none() && self.own == Slot::default() {
            (self.edition, self.first) = (other.edition, other.first.clone());
        }
        self.slot_mut(other.first.as_deref()).absorb(other.own);
        for (edition, slot) in other.editions {
            self.slot_mut(Some(&edition)).absorb(slot);
        }
    }
}

/// A game's selection as the list resolves it.
#[derive(Default)]
pub struct Chosen {
    /// The engine in use; `None`: the one of the game's own trainer.
    pub active: Option<EngineId>,
    /// Each engine's choice in use, then its others, newest first.
    pub engines: Vec<(EngineId, Option<Ref>, Vec<Ref>)>,
}

/// A choice taken off a game, for `Selections::restore`.
pub struct Removed {
    game: GameId,
    engine: String,
    names: String,
    was: Vec<(Option<String>, Was)>,
}

impl Removed {
    pub fn game(&self) -> &GameId {
        &self.game
    }

    /// The engine it was taken off.
    pub fn engine(&self) -> Option<EngineId> {
        EngineId::new(&self.engine)
    }
}

pub struct Selections(Stored<File>);

impl Selections {
    /// The first load takes `trainer-links.json`'s links as pending; saved with the first change.
    pub fn load(paths: &Paths) -> Self {
        let first = !paths.selection().exists();
        let mut stored = Stored::<File>::load(paths.selection());
        if first {
            // One that does not parse would hold a moved install's own back (`absorb`).
            let valid = Links::older_trainers(paths).into_iter().filter(|(_, link)| Ref::parse(link).is_some());
            let pending = valid
                .map(|(game, link)| (game, Selection { own: Slot { legacy: Some(link), ..Default::default() }, ..Default::default() }));
            stored.get_mut().games.extend(pending);
        }
        Self(stored)
    }

    /// The edition of `game` the user picked, by its file.
    pub fn edition(&self, game: &GameId) -> Option<&str> {
        self.0.games.get(game)?.edition.as_deref()
    }

    /// Uses the edition `to` of `game`, the first time instead of `from`: what the game had was that one's.
    pub fn use_edition(&mut self, game: &GameId, from: &str, to: &str) {
        self.edit(game, |selection| {
            if selection.edition.replace(to.into()).is_none() {
                selection.first = Some(from.into());
                // A selection moved here may have brought its own.
                if let Some(moved) = selection.editions.remove(from) {
                    selection.own.absorb(moved);
                }
            }
        });
    }

    /// What `game` uses as `edition` (`None`: not told apart). The other editions' choices are only offered.
    pub fn chosen(&self, game: &GameId, edition: Option<&str>) -> Chosen {
        let Some(selection) = self.0.games.get(game) else { return Chosen::default() };
        let mut engines: Vec<(EngineId, Option<Ref>, Vec<Ref>)> = Vec::new();
        let mine = selection.slots().filter(|(of, _)| *of == edition);
        let others = selection.slots().filter(|(of, _)| *of != edition);
        for (of, slot) in mine.chain(others) {
            for (engine, names) in slot.engines() {
                let Some(id) = EngineId::new(engine) else { continue };
                let at = engines.iter().position(|(had, ..)| *had == id).unwrap_or_else(|| {
                    engines.push((id, None, Vec::new()));
                    engines.len() - 1
                });
                let (_, current, kept) = &mut engines[at];
                if of == edition {
                    *current = slot.choices.get(engine).and_then(|names| Ref::parse(names));
                }
                for names in names.filter_map(|names| Ref::parse(names)) {
                    if current.as_ref() != Some(&names) && !kept.contains(&names) {
                        kept.push(names);
                    }
                }
            }
        }
        Chosen { active: selection.active.as_deref().and_then(EngineId::new), engines }
    }

    /// Uses `choice` for `game` as `edition`, the one it replaces kept. Saved at once.
    pub fn choose(&mut self, game: &GameId, edition: Option<&str>, choice: &Choice) {
        self.edit(game, |selection| {
            selection.active = Some(choice.offer.engine.as_str().into());
            selection.slot_mut(edition).take(choice);
        });
    }

    /// Uses `game`'s own trainer again: its engine (`engine`, `None` without one) in use, that engine's choice
    /// forgotten; the other engines' stay.
    pub fn own(&mut self, game: &GameId, edition: Option<&str>, engine: Option<&EngineId>) {
        self.edit(game, |selection| {
            let slot = selection.slot_mut(edition);
            if let Some(engine) = engine {
                slot.choices.remove(engine.as_str());
            }
            slot.legacy = None;
            selection.active = None;
        });
    }

    /// Uses `engine`'s choice for `game`, or none when it has none.
    pub fn activate(&mut self, game: &GameId, engine: &EngineId) {
        self.edit(game, |selection| selection.active = Some(engine.as_str().into()));
    }

    /// Takes `trainer` (`Choice::names`) off `game`'s `engine`, whichever edition has it: where in use, that one's newest
    /// other takes its place.
    pub fn remove(&mut self, game: &GameId, engine: &EngineId, trainer: &Ref) -> Option<Removed> {
        let (engine, names) = (engine.as_str().to_owned(), trainer.to_string());
        let mut was = Vec::new();
        self.edit(game, |selection| {
            was = selection.slots_mut().filter_map(|(of, slot)| Some((of.map(str::to_owned), slot.remove(&engine, &names)?))).collect();
        });
        (!was.is_empty()).then(|| Removed { game: game.clone(), engine, names, was })
    }

    /// Puts a removed choice back where it was.
    pub fn restore(&mut self, Removed { game, engine, names, was }: Removed) {
        self.edit(&game, |selection| {
            for (edition, was) in was {
                selection.slot_mut(edition.as_deref()).restore(&engine, names.clone(), was);
            }
        });
    }

    /// Takes `trainer` off every game, pending links too; saved when one held it.
    pub fn purge(&mut self, trainer: &Ref) {
        let names = trainer.to_string();
        if !self.0.games.values().any(|selection| selection.slots().any(|(_, slot)| slot.holds(&names))) {
            return;
        }
        self.0.edit(|file| {
            file.games.values_mut().flat_map(Selection::slots_mut).for_each(|(_, slot)| slot.purge(&names));
            file.games.retain(|_, selection| selection.tidied());
        });
    }

    /// An older build's links include games missing from the current scan.
    pub(super) fn resolve(&mut self, catalog: &[model::Game], imports: &[model::Imported]) {
        let slots = self.0.games.iter().flat_map(|(game, selection)| selection.slots().map(move |(of, slot)| (game, of, slot)));
        let pending: Vec<_> = slots.filter_map(|(game, of, slot)| Some((game, of, Ref::parse(slot.legacy.as_deref()?)?))).collect();
        let listed = super::choice::lookup(catalog, imports, pending.iter().map(|(.., link)| link));
        let found: Vec<(GameId, Option<String>, Choice)> =
            pending.into_iter().filter_map(|(game, of, link)| Some((game.clone(), of.map(str::to_owned), listed.get(&link)?))).collect();
        if !found.is_empty() {
            self.0.edit(|file| {
                for (game, edition, choice) in &found {
                    let selection = file.games.entry(game.clone()).or_default();
                    if selection.edition == *edition {
                        selection.active = Some(choice.offer.engine.as_str().into());
                    }
                    selection.slot_mut(edition.as_deref()).take(choice);
                }
            });
        }
    }

    /// Takes each game's selection to the row its key moved to (`Library::moved_to`), merged with the row's own.
    pub fn moved(&mut self, moved_to: impl Fn(&GameId) -> Option<GameId>) {
        let moves: Vec<(GameId, GameId)> = self.0.games.keys().filter_map(|key| Some((key.clone(), moved_to(key)?))).collect();
        if moves.is_empty() {
            return;
        }
        self.0.edit(|file| {
            for (from, to) in moves {
                if let Some(selection) = file.games.remove(&from) {
                    file.games.entry(to).or_default().absorb(selection);
                }
            }
        });
    }

    /// Changes `game`'s selection and saves it; one left empty goes.
    fn edit(&mut self, game: &GameId, change: impl FnOnce(&mut Selection)) {
        self.0.edit(|file| {
            let selection = file.games.entry(game.clone()).or_default();
            change(selection);
            if !selection.tidied() {
                file.games.remove(game);
            }
        });
    }

    /// The choice in use, else the pending link.
    pub(super) fn in_use(&self, game: &GameId) -> Option<Ref> {
        let selection = self.0.games.get(game)?;
        let (_, slot) = selection.slots().find(|(of, _)| *of == selection.edition.as_deref())?;
        let active = selection.active.as_ref().and_then(|engine| slot.choices.get(engine));
        active.or(slot.legacy.as_ref()).and_then(|names| Ref::parse(names))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record's trainer with `record`, else an import.
    fn choice(id: &str, engine: &str, record: Option<&str>) -> Choice {
        let offer = model::Offer {
            id: Ref::parse(id).unwrap(),
            engine: model::EngineId::new(engine).unwrap(),
            cheats: 1,
            builds: None,
            revision: None,
            retired: false,
        };
        Choice { offer, name: "".into(), record: record.and_then(Ref::parse) }
    }

    #[test]
    fn each_engine_keeps_its_choice_and_going_back_to_its_own_forgets_only_the_one_in_use() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let game = GameId::parse("store:steam:1@c:\\g").unwrap();
        // A record that shares another's trainer is kept as itself.
        let (borrowed, table) = (choice("wand:2", "wand", Some("wand:5")), choice("tables:a", "cheat-engine", None));
        let mut selections = Selections::load(&paths);
        selections.choose(&game, None, &borrowed);
        selections.choose(&game, None, &table);
        assert_eq!(Selections::load(&paths).in_use(&game), Ref::parse("tables:a"), "the last engine's, kept");
        selections.choose(&game, None, &borrowed);
        assert_eq!(selections.in_use(&game), Ref::parse("wand:5"), "back to the other engine's choice");
        selections.own(&game, None, Some(&model::EngineId::new("wand").unwrap()));
        assert_eq!(selections.in_use(&game), None, "its own");
        let saved = std::fs::read_to_string(paths.selection()).unwrap();
        assert!(saved.contains("tables:a") && !saved.contains("wand:5"), "the one in use went, the table stayed: {saved}");

        // A row whose own has nothing in use takes a moved one's, keeping its other choices.
        let moved = GameId::parse("store:steam:1@c:\\h").unwrap();
        selections.choose(&moved, None, &borrowed);
        selections.moved(|key| (key == &moved).then(|| game.clone()));
        assert_eq!(selections.in_use(&game), Ref::parse("wand:5"));
        selections.choose(&game, None, &table);
        assert_eq!(selections.in_use(&game), Ref::parse("tables:a"), "the table kept");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_game_with_no_edition_picked_is_written_as_before_editions() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-same-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let game = GameId::parse("store:steam:1@c:\\g").unwrap();
        let mut selections = Selections::load(&paths);
        for table in ["tables:a", "tables:b"] {
            selections.choose(&game, None, &choice(table, "ce", None));
        }
        let saved: String = std::fs::read_to_string(paths.selection()).unwrap().split_whitespace().collect();
        assert!(saved.contains(r#":{"active":"ce","choices":{"ce":"tables:b"},"kept":{"ce":["tables:a"]}}}"#), "{saved}");
        assert_eq!(Selections::load(&paths).chosen(&game, None).engines, selections.chosen(&game, None).engines);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn choices_from_before_the_first_edition_stay_its_own_through_an_undo_and_a_move() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-first-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let [game, moved] = ["store:steam:1@c:\\g", "store:steam:1@c:\\h"].map(|id| GameId::parse(id).unwrap());
        let table = choice("tables:a", "ce", None);
        let mut selections = Selections::load(&paths);
        let used = |selections: &Selections, game, edition| selections.chosen(game, edition).engines.pop().unwrap().1;
        selections.choose(&game, None, &table);
        let removed = selections.remove(&game, &table.offer.engine, table.names()).unwrap();
        selections.use_edition(&game, "one.exe", "two.exe");
        selections.restore(removed);
        assert_eq!(used(&selections, &game, Some("two.exe")), None);
        assert_eq!(used(&selections, &game, Some("one.exe")).as_ref(), Some(table.names()));

        // The row it moves to has its own by now: each keeps its edition's.
        let other = choice("tables:b", "ce", None);
        selections.choose(&moved, None, &other);
        selections.moved(|key| (key == &game).then(|| moved.clone()));
        assert_eq!(used(&selections, &moved, None).as_ref(), Some(other.names()));
        assert_eq!(used(&selections, &moved, Some("one.exe")).as_ref(), Some(table.names()));
        selections.use_edition(&moved, "one.exe", "two.exe");
        assert_eq!(used(&selections, &moved, Some("one.exe")).as_ref(), Some(other.names()), "the row's own first");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_older_links_file_is_pending_until_its_offer_is_listed_then_kept_with_its_engine() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-old-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        std::fs::create_dir_all(&dir).unwrap();
        let old = r#"{"version": 2, "links": {"wand:1": "wand:2", "store:steam:3@c:\\g": "tables:a"}}"#;
        std::fs::write(paths.trainer_links(), old).unwrap();
        let (record, row) = (GameId::parse("wand:1").unwrap(), GameId::parse("store:steam:3@c:\\g").unwrap());
        let mut selections = Selections::load(&paths);
        assert_eq!(selections.in_use(&record), Ref::parse("wand:2"), "pending, already in use");
        assert!(!paths.selection().exists(), "nothing saved before a change");
        let mut listed = super::super::tests::record("wand:2", "t", "steam:2", Some(&[1]));
        listed.trainer.as_mut().unwrap().engine = model::EngineId::new("wand").unwrap();
        selections.resolve(&[listed], &[]);
        selections.moved(|key| (key == &record).then(|| GameId::parse("store:steam:9@c:\\h").unwrap()));
        let saved = std::fs::read_to_string(paths.selection()).unwrap();
        assert!(saved.contains(r#""wand": "wand:2""#) && saved.contains(r#""legacy": "tables:a""#), "{saved}");
        let selections = Selections::load(&paths);
        assert_eq!(selections.in_use(&GameId::parse("store:steam:9@c:\\h").unwrap()), Ref::parse("wand:2"), "moved with its row");
        assert_eq!(selections.in_use(&row), Ref::parse("tables:a"), "still pending");
        assert_eq!(std::fs::read_to_string(paths.trainer_links()).unwrap(), old, "the older file left as it is");
        std::fs::write(paths.trainer_links(), r#"{"links": {"wand:5": "wand:6"}}"#).unwrap();
        assert_eq!(Selections::load(&paths).in_use(&GameId::parse("wand:5").unwrap()), None, "read on the first load only");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Each engine's in use, then its kept ones, as names.
    fn listed(selections: &Selections, game: &GameId) -> Vec<(String, Option<String>, Vec<String>)> {
        let names = |id: &Ref| id.to_string();
        let chosen = selections.chosen(game, None).engines.into_iter();
        chosen
            .map(|(engine, current, kept)| (engine.as_str().to_owned(), current.as_ref().map(names), kept.iter().map(names).collect()))
            .collect()
    }

    #[test]
    fn a_new_table_keeps_the_one_it_replaces_and_removing_the_one_in_use_brings_the_newest_back_until_undone() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-kept-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let game = GameId::parse("store:steam:1@c:\\g").unwrap();
        let ce = model::EngineId::new("ce").unwrap();
        let table = |id: &str| choice(id, "ce", None);
        let mut selections = Selections::load(&paths);
        for id in ["tables:a", "tables:b", "tables:c", "tables:a"] {
            selections.choose(&game, None, &table(id));
        }
        let kept =
            |current: &str, kept: &[&str]| vec![("ce".to_owned(), Some(current.to_owned()), kept.iter().map(|k| k.to_string()).collect())];
        assert_eq!(listed(&selections, &game), kept("tables:a", &["tables:c", "tables:b"]), "newest first, none twice");

        let removed = selections.remove(&game, &ce, &Ref::parse("tables:a").unwrap()).unwrap();
        assert_eq!(listed(&Selections::load(&paths), &game), kept("tables:c", &["tables:b"]), "the newest kept takes its place, saved");
        selections.restore(removed);
        assert_eq!(listed(&selections, &game), kept("tables:a", &["tables:c", "tables:b"]), "undone where it was");
        let removed = selections.remove(&game, &ce, &Ref::parse("tables:b").unwrap()).unwrap();
        selections.restore(removed);
        assert_eq!(listed(&selections, &game), kept("tables:a", &["tables:c", "tables:b"]));
        assert!(selections.remove(&game, &ce, &Ref::parse("tables:z").unwrap()).is_none(), "not held: nothing to undo");

        selections.purge(&Ref::parse("tables:a").unwrap());
        selections.purge(&Ref::parse("tables:c").unwrap());
        assert_eq!(listed(&selections, &game), kept("tables:b", &[]));
        selections.remove(&game, &ce, &Ref::parse("tables:b").unwrap());
        assert_eq!(selections.chosen(&game, None).active, Some(ce), "the engine stays in use with none");
        assert!(listed(&selections, &game).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_moved_rows_choices_join_the_rows_own_after_them_and_none_is_lost() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-merge-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let (row, moved) = (GameId::parse("store:steam:1@c:\\g").unwrap(), GameId::parse("store:steam:1@d:\\g").unwrap());
        let mut selections = Selections::load(&paths);
        for (game, id) in [(&row, "tables:a"), (&moved, "tables:b"), (&moved, "tables:c"), (&moved, "tables:a")] {
            selections.choose(game, None, &choice(id, "ce", None));
        }
        selections.moved(|key| (key == &moved).then(|| row.clone()));
        let names = |list: &[&str]| list.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        assert_eq!(listed(&selections, &row), [("ce".to_owned(), Some("tables:a".to_owned()), names(&["tables:c", "tables:b"]))]);

        // The row's own engine in use: it takes the moved one's engine, its own table stays in use, none twice.
        let (row, moved) = (GameId::parse("store:steam:2@c:\\g").unwrap(), GameId::parse("store:steam:2@d:\\g").unwrap());
        let wand = choice("wand:2", "wand", Some("wand:2"));
        for id in ["tables:a", "tables:b"] {
            selections.choose(&row, None, &choice(id, "ce", None));
        }
        selections.choose(&row, None, &wand);
        selections.own(&row, None, Some(&wand.offer.engine));
        selections.choose(&moved, None, &choice("tables:a", "ce", None));
        selections.moved(|key| (key == &moved).then(|| row.clone()));
        assert_eq!(listed(&selections, &row), [("ce".to_owned(), Some("tables:b".to_owned()), names(&["tables:a"]))]);
        assert_eq!(selections.chosen(&row, None).active.map(|engine| engine.as_str().to_owned()).as_deref(), Some("ce"));

        // Its own trainer again forgets its engine's choice only.
        selections.choose(&row, None, &wand);
        selections.activate(&row, &model::EngineId::new("ce").unwrap());
        selections.own(&row, None, Some(&model::EngineId::new("wand").unwrap()));
        assert_eq!(listed(&selections, &row), [("ce".to_owned(), Some("tables:b".to_owned()), names(&["tables:a"]))]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
