//! The user's collections of a trainer, and the one a run has on.

use std::time::Duration;

use client::{
    library::GameId,
    profile::{Active, Collection},
    trainer::{Sheet, SheetId},
};
use gpui_kit::Context;

use super::{TrainerEvent, Trainers};

/// A dragged value is written once it rests.
const SETTLE: Duration = Duration::from_millis(400);

impl Trainers {
    /// Adds a collection filled by `fill`: its id, none without a name or past the limit.
    pub fn collect(
        &mut self,
        game: &GameId,
        (name, icon, color): (&str, &str, u8),
        fill: impl FnOnce(&Sheet, &mut Collection),
        cx: &mut Context<Self>,
    ) -> Option<u32> {
        let mut made = None;
        let add = |sheet: &Sheet, profile: &mut client::profile::TrainerProfile| {
            if let Some(collection) = profile.collect(name, icon, color) {
                fill(sheet, collection);
                made = Some(collection.id);
            }
        };
        if self.edit_sheet(game, add) {
            self.changed(game, cx);
        }
        made
    }

    pub fn edit_collection(&mut self, game: &GameId, id: u32, change: impl FnOnce(&Sheet, &mut Collection), cx: &mut Context<Self>) {
        let Some(sheet) = self.shelf.sheet(game) else { return };
        self.profiles.change_trainer(&sheet.trainer, |profile| {
            if let Some(collection) = profile.collections.iter_mut().find(|collection| collection.id == id) {
                change(sheet, collection);
            }
        });
        self.saving = cx.spawn(async move |trainers, cx| {
            cx.background_executor().timer(SETTLE).await;
            trainers.update(cx, |trainers, _| trainers.profiles.flush()).ok();
        });
        cx.emit(TrainerEvent::Collected(game.clone()));
        cx.notify();
    }

    /// What it turned on in a run stays on.
    pub fn delete_collection(&mut self, game: &GameId, id: u32, cx: &mut Context<Self>) {
        if self.edit_sheet(game, |_, profile| profile.delete_collection(id)) {
            self.changed(game, cx);
        }
    }

    /// The run of `sheet` has `active` on now, its writes sent.
    pub fn own(&mut self, sheet: SheetId, active: Option<Active>, cx: &mut Context<Self>) {
        let Some(game) = self.shelf.game_of(sheet).cloned() else { return };
        let Some(copy) = self.shelf.exact_mut(sheet) else { return };
        copy.own(active);
        self.changed(&game, cx);
    }
}
