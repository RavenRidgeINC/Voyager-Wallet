//! What moves on a page that stays: the accounts of a coin, rows that come and go, another account's name, and the
//! planet after its first check.
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlCanvasElement, HtmlElement};

use super::frames::{Short, still};
use super::planets::{ink, paint};
use super::{Ui, all, element, find, out_of_reach, plain, scroll_to, set, window};
use crate::motion::{
    COIN, Clock, ENGRAVE, GAP, GAP_BY, LEAVE, LEAVE_BY, LINE, MARK, NAME, NAME_BY, arrive, ease,
    mix,
};

/// Slides these from this far below their places, or above.
fn drop_in(elements: &[Element], from: f64) -> impl Fn(f64) + 'static {
    let elements = elements.to_vec();
    move |t| {
        let y = from * (1.0 - ease(t));
        for element in &elements {
            set(element, "transform", &format!("translateY({y}px)"));
        }
    }
}

impl Ui {
    /// The other list is there already. The line under its name follows, from where it was `before`.
    pub(super) fn underline(&mut self, before: Option<Clock>) {
        let Some(line) = self.find(".trace") else {
            return;
        };
        let names: Vec<_> = all(&self.page, ".seg button").collect();
        let [first, second] = &names[..] else {
            return;
        };
        let [(from, narrow), (to, wide)] = [first, second].map(|name| {
            let place = name.get_bounding_client_rect();
            (place.x(), place.width())
        });
        // It belongs to the name it goes to, so that is the place it is measured from.
        let coins = second.contains(Some(&line));
        let (left, width) = if coins { (to, wide) } else { (from, narrow) };
        let moved = line.clone();
        let draw = move |k| {
            let (x, share) = (mix(from, to, k) - left, mix(narrow, wide, k) / width);
            let place = format!("translateX({x}px) scaleX({share})");
            set(&moved, "transform", &place);
        };
        let start = before.unwrap_or(Clock::resting(f64::from(u8::from(!coins))));
        self.moves
            .line
            .begin(Rc::new(()), start, draw, move |_| plain(&line));
        self.moves.line.turn(coins, LINE);
    }

    /// Opens or closes the accounts that hold a coin.
    pub(super) fn unfold(&mut self, symbol: &str) {
        let open = self.app.unfolded.contains(symbol);
        let Some(coin) = self.find(&format!(r#".coin[data-key="{symbol}"]"#)) else {
            return;
        };
        if self.moves.coin.get().is_none_or(|moving| *moving != symbol) {
            self.moves.settle();
            self.begin_coin(symbol, &coin, !open);
        }
        let _ = coin.class_list().toggle_with_force("open", open);
        if let Some(button) = find(&coin, ".hit") {
            let _ = button.set_attribute("aria-expanded", if open { "true" } else { "false" });
        }
        if let Some(split) = find(&coin, ".split") {
            let _ = split.toggle_attribute_with_force("inert", !open);
        }
        self.drawn = self.app.page();
        self.moves.coin.turn(open, COIN);
    }

    /// It keeps the room of the open coin until the end. The rows below only seem to be further up.
    fn begin_coin(&mut self, symbol: &str, coin: &Element, from: bool) {
        let Some(split) = find(coin, ".split") else {
            return;
        };
        // Closing can leave the page too short for where it was scrolled to. The browser would move up at once.
        let place = || window().scroll_y().unwrap_or(0.0);
        let here = place();
        let _ = coin.class_list().remove_1("open");
        let there = place();
        let _ = coin.class_list().add_1("expanded");
        if here != there {
            scroll_to(here);
        }
        // Planets have no size to be drawn in while they are folded away.
        paint(coin, false);
        let height = split.get_bounding_client_rect().height();
        let below = self.after(coin);
        let arrows: Vec<_> = all(coin, ".car").collect();
        let moved: Vec<_> = [&below[..], &arrows, std::slice::from_ref(&split)].concat();
        let draw = move |k: f64| {
            let closed = (1.0 - k) * 100.0;
            set(&split, "clip-path", &format!("inset(0 0 {closed}%)"));
            for row in &below {
                set(
                    row,
                    "transform",
                    &format!("translateY({}px)", height * (k - 1.0)),
                );
            }
            for arrow in &arrows {
                set(arrow, "transform", &format!("rotate({}deg)", 180.0 * k));
            }
            if here != there {
                scroll_to(mix(there, here, k));
            }
        };
        let coin = coin.clone();
        let done = move |_| {
            let _ = coin.class_list().remove_1("expanded");
            moved.iter().for_each(plain);
        };
        let at = Clock::resting(f64::from(u8::from(from)));
        self.moves
            .coin
            .begin(Rc::new(symbol.to_owned()), at, draw, done);
    }

    /// Everything in the list below this row.
    fn after(&self, row: &Element) -> Vec<Element> {
        let rows = std::iter::successors(row.next_element_sibling(), Element::next_element_sibling);
        rows.chain(self.find(".more")).collect()
    }

    /// The row of a new account comes out from under the line above it and stays marked for a moment.
    pub(super) fn enter_row(&mut self, id: u32) {
        let row = self.find(&format!(r#".rows > [data-key="{id}"]"#));
        let Some((row, glow)) = row.zip(element("glow", "")).filter(|_| !still()) else {
            return;
        };
        let below = self.after(&row);
        let slide = drop_in(&below, -row.get_bounding_client_rect().height());
        let _ = row.append_child(&glow);
        let mark = glow.clone();
        self.moves.parts.push(Short::new(
            0.0,
            MARK,
            move |t| set(&mark, "opacity", &(1.0 - t).to_string()),
            move || glow.remove(),
        ));
        let moved = row.clone();
        let draw = move |t| {
            let left = 1.0 - ease(t);
            let clip = format!(
                "inset({}px -12px calc((100% - {GAP_BY}px) * {left}))",
                GAP_BY * left
            );
            set(&moved, "clip-path", &clip);
            let up = -GAP_BY * left;
            set(&moved, "transform", &format!("translateY({up}px)"));
            slide(t);
        };
        let done = move || below.iter().chain([&row]).for_each(plain);
        self.moves.parts.push(Short::new(0.0, GAP, draw, done));
    }

    /// A removed account: its name and planet slide away, then the rows below close the gap.
    pub(super) fn leave_row(&mut self, html: &str, at: usize) {
        let list = self.find(".list");
        let Some((list, ghost)) = list
            .zip(element("row departing", html))
            .filter(|_| !still())
        else {
            return;
        };
        let rows: Vec<HtmlElement> = all(&list, ".rows > li")
            .filter_map(|row| row.dyn_into().ok())
            .collect();
        let top = match (rows.get(at), rows.last()) {
            (Some(row), _) => row.offset_top(),
            (None, last) => last.map_or(0, |row| row.offset_top() + row.offset_height()),
        };
        out_of_reach(&ghost, true);
        set(&ghost, "top", &format!("{top}px"));
        let _ = list.append_child(&ghost);
        paint(&ghost, false);
        let rows = rows.into_iter().skip(at).map(Element::from);
        let below: Vec<_> = rows.chain(self.find(".more")).collect();
        let slide = drop_in(&below, f64::from(ghost.offset_height()));
        let gone = ghost.clone();
        let draw = move |t| {
            let gone_by = ease(t);
            set(
                &gone,
                "transform",
                &format!("translateX({}px)", -LEAVE_BY * gone_by),
            );
            set(
                &gone,
                "clip-path",
                &format!("inset(0 {}% 0 0)", 100.0 * gone_by),
            );
        };
        self.moves
            .parts
            .push(Short::new(0.0, LEAVE, draw, move || ghost.remove()));
        let done = move || below.iter().for_each(plain);
        self.moves.parts.push(Short::new(LEAVE, GAP, slide, done));
    }

    /// Another account's name comes up on the page that stays.
    pub(super) fn enter_name(&mut self) {
        let Some(name) = self.find(".who").filter(|_| !still()) else {
            return;
        };
        let moved = name.clone();
        let draw = move |t| {
            let left = 1.0 - arrive(t);
            set(
                &moved,
                "clip-path",
                &format!("inset(0 0 {}%)", 100.0 * left),
            );
            set(
                &moved,
                "transform",
                &format!("translateY({}px)", NAME_BY * left),
            );
        };
        self.moves
            .parts
            .push(Short::new(0.0, NAME, draw, move || plain(&name)));
    }

    /// The sketch becomes an engraving, once it is at its place.
    pub(super) fn engrave(&mut self, planet: HtmlCanvasElement) {
        let (hand, page) = (self.hand, self.moves.page.clock());
        let wait = page.map_or(0.0, |clock| clock.left());
        let draw = move |t: f64| ink(&planet, t as f32, hand);
        self.moves
            .parts
            .push(Short::new(wait, ENGRAVE, draw, || {}));
    }
}
