//! THIS SPOT, a right click's popover beside the spot.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, Bounds, Context, Div, ElementId, EventEmitter, IntoElement, SharedString, Stateful,
    component::{h_flex, v_flex},
    div, point,
    prelude::*,
    px, size,
};
use i18n::Key;
use model::{Map, Point};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Side, Size, Variant, caption, icon, icon_button, popover_at, pressable, text},
};

use super::Stage;
use crate::{
    map::{MapEvent, board::Board},
    ui::{assets::Icon, key, text::t},
};

const WIDTH: f32 = 268.;
const RING: f32 = 12.;

pub(super) struct Target {
    pub at: Point,
    pub region: Option<Rc<str>>,
}

impl EventEmitter<MapEvent> for Stage {}

impl Stage {
    /// The popover, and the ring it stands beside.
    pub(super) fn spot(&mut self, map: &Map, board: &Board, cx: &Context<Self>) -> Vec<AnyElement> {
        let (width, height) = self.size();
        let at = self.shown.target.as_ref().zip(self.camera).map(|(target, camera)| camera.to_view(target.at, (width, height)));
        // Zoomed or moved out of the view, the spot goes.
        let at = at.filter(|(x, y)| (0. ..=width).contains(x) && (0. ..=height).contains(y));
        if at.is_none() {
            self.shown.target = None;
        }
        let ring = at.map(|(x, y)| {
            let at = point(px(x as f32 - RING / 2.), px(y as f32 - RING / 2.));
            self.spot_at = Bounds::new(self.bounds.origin + at, size(px(RING), px(RING)));
            let ring = div().absolute().left(at.x).top(at.y).size(px(RING)).rounded_full().border_2();
            ring.border_color(tokens(cx).color.accent.base)
        });
        let content = self.shown.target.as_ref().map(|target| self.spot_menu(target, map, board, cx));
        let (open, stage) = (content.is_some(), cx.weak_entity());
        let popover = popover_at(t(cx, key::MAP_THIS_SPOT), "map-spot", self.spot_at, move |_, _, _| div().children(content))
            .absolute()
            .side(Side::Right)
            .width(px(WIDTH))
            .open(open)
            .on_open_change(move |open, window, cx| {
                if !open {
                    _ = stage.update(cx, |stage, cx| stage.close_spot(window, cx));
                }
            });
        ring.map(IntoElement::into_any_element).into_iter().chain([popover.into_any_element()]).collect()
    }

    fn spot_menu(&self, target: &Target, map: &Map, board: &Board, cx: &Context<Self>) -> Div {
        let (at, tk) = (target.at, tokens(cx));
        let download = target.region.clone().filter(|_| !self.transferring).map(|region| {
            action("map-spot-download", key::MAP_DOWNLOAD_REGION, Icon::Download, cx).on_press(cx.listener(move |stage, _, window, cx| {
                stage.close_spot(window, cx);
                cx.emit(MapEvent::Download(Some(region.clone())));
            }))
        });
        let close = icon_button("map-spot-close", t(cx, key::CLOSE), icon(Icon::Close.path(), 10., tk.color.text_3), 24., cx)
            .on_press(cx.listener(|stage, _, window, cx| stage.close_spot(window, cx)));
        let head = h_flex()
            .items_start()
            .justify_between()
            .child(
                v_flex()
                    .gap(tk.u(0.5))
                    .child(text(Text::Meta, t(cx, key::MAP_THIS_SPOT), cx).text_color(tk.color.text_3))
                    .children(coordinates(map, at, cx).map(|xy| text(Text::Code, xy, cx).text_color(tk.color.text_1))),
            )
            .child(close);
        let add = action("map-spot-pin", key::MAP_ADD_PIN, Icon::Place, cx).on_press(cx.listener(move |stage, _, window, cx| {
            // First: the new pin's card takes the focus for its name.
            stage.close_spot(window, cx);
            stage.board.update(cx, |board, cx| board.add_mark(at, None, false, cx));
        }));
        let teleport = board.teleports(map).then(|| {
            let off = board.teleport_off(board.can_teleport_to_plane(map));
            let teleport = action("map-spot-teleport", key::MAP_TELEPORT_HERE, Icon::Zap, cx).on_press_unless(
                off.is_some(),
                cx.listener(move |stage, _, window, cx| {
                    stage.close_spot(window, cx);
                    stage.board.update(cx, |board, cx| board.teleport_to_plane(at, cx));
                }),
            );
            let reason = off.map(|why| text(Text::Hint, t(cx, why), cx).text_color(tk.color.text_4));
            v_flex().gap(tk.u(1.5)).child(teleport).children(reason)
        });
        v_flex().gap(tk.u(1.5)).child(head).child(add).children(download).children(teleport)
    }
}

fn action(id: &'static str, label: Key, glyph: Icon, cx: &Context<Stage>) -> Stateful<Div> {
    let tk = tokens(cx);
    let name = t(cx, label);
    pressable(id, name.clone(), Variant::Outline, Role::Neutral, Size::Md, cx)
        .w_full()
        .justify_start()
        .gap(tk.u(2.5))
        .child(icon(glyph.path(), 15., tk.color.text_2))
        .child(caption((ElementId::from(id), "label"), name, Size::Md, cx).min_w_0().text_color(tk.color.text_1))
}

/// The game's coordinates of the spot along the plane, on a map that has them.
fn coordinates(map: &Map, at: Point, cx: &Context<Stage>) -> Option<SharedString> {
    let frame = map.frame.as_ref()?;
    let position = frame.to_game(at, 0.);
    let [along, across] = [frame.axes[0], frame.axes[1]].map(|axis| format!("{} {:.0}", t(cx, key::MAP_AXES[axis]), position[axis]));
    Some(format!("{along}  {across}").into())
}
