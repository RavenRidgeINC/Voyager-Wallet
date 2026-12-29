//! Draws the planets. The style sheet decides their size and colour.
use std::cell::RefCell;
use voyager_core::Chain;
use voyager_drawing::{Planet, planet};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement};

use super::{all, document, matches, style, window};
use crate::motion::{ease, mix};

/// Everything that makes a drawing what it is: network, size, colour, dark or light, sketch or engraving, the big one.
type Kind = (Chain, u32, String, bool, bool, bool);

/// More than any window needs. Zooming and new colours leave some behind.
const KEPT: usize = 40;

thread_local! {
    /// Finished drawings. A long list has the same few planets again and again, and each takes milliseconds to draw.
    static DRAWN: RefCell<Vec<(Kind, HtmlCanvasElement)>> = RefCell::default();
}

/// Draws every planet that is new or has another size now. `anew` is for new colours.
pub fn paint(root: &Element, anew: bool) {
    for element in all(root, "canvas[data-planet]") {
        if let Ok(canvas) = element.dyn_into::<HtmlCanvasElement>()
            && (anew || raster(&canvas) != canvas.width())
        {
            let known = if canvas.has_attribute("data-sketch") {
                0.0
            } else {
                1.0
            };
            ink(&canvas, known, 0);
        }
    }
}

fn scale() -> f64 {
    window().device_pixel_ratio().clamp(1.0, 2.0)
}

/// The size of the picture, or nothing if the canvas isn't on the page.
fn raster(canvas: &HtmlCanvasElement) -> u32 {
    (f64::from(canvas.client_width()) * scale()) as u32
}

/// Draws one planet between sketch and engraving. Another `hand` draws the lines of the sketch a little differently.
pub fn ink(canvas: &HtmlCanvasElement, known: f32, hand: u32) {
    let _ = show(canvas, known, hand);
}

fn show(canvas: &HtmlCanvasElement, known: f32, hand: u32) -> Option<()> {
    let raster = raster(canvas);
    if raster == 0 {
        return None;
    }
    let chain = Chain::parse(&canvas.get_attribute("data-planet")?)?;
    // The band is dark in both themes.
    let on_band = canvas.closest("header").ok()?.is_some();
    let dark = on_band || matches("(prefers-color-scheme: dark)");
    let (color, big) = (style(canvas, "color"), canvas.class_name() == "hero");
    let kind = (chain, raster, color, dark, known == 1.0, big);
    let over = known == 0.0 || known == 1.0;
    if hand > 0 || !over {
        return draw(canvas, &kind, known, hand);
    }
    let kept = DRAWN.with_borrow(|drawn| {
        let same = drawn.iter().find(|(other, _)| *other == kind);
        same.map(|(_, drawing)| drawing.clone())
    });
    let drawing = match kept {
        Some(drawing) => drawing,
        None => {
            let new = document().create_element("canvas").ok()?.dyn_into().ok()?;
            draw(&new, &kind, known, hand)?;
            DRAWN.with_borrow_mut(|drawn| {
                if drawn.len() >= KEPT {
                    drawn.clear();
                }
                drawn.push((kind, new.clone()));
            });
            new
        }
    };
    let context = clean(canvas, raster)?;
    let copied = context.draw_image_with_html_canvas_element(&drawing, 0.0, 0.0);
    copied.ok()
}

/// The empty canvas in this size.
fn clean(canvas: &HtmlCanvasElement, raster: u32) -> Option<CanvasRenderingContext2d> {
    canvas.set_width(raster);
    canvas.set_height(raster);
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

fn draw(canvas: &HtmlCanvasElement, kind: &Kind, known: f32, hand: u32) -> Option<()> {
    let (chain, raster, color, dark, _, big) = kind;
    let (context, scale) = (clean(canvas, *raster)?, scale());
    let width = f64::from(*raster) / scale;
    context.scale(scale, scale).ok()?;
    context.translate(width / 2.0, width / 2.0).ok()?;
    context.set_fill_style_str(color);
    context.set_stroke_style_str(color);

    // Pencil lines reach beyond the globe, and the big planet is cut off by the band anyway.
    let share = if *big {
        0.47
    } else {
        mix(0.37, 0.46, ease(f64::from(known)))
    };
    let place = Chain::ALL.iter().position(|other| other == chain)?;
    let shapes = planet(&Planet {
        chain: *chain,
        radius: (width * share) as f32,
        spin: 1.2 + place as f32,
        known,
        dark: *dark,
        hand,
    });
    for shape in shapes {
        context.set_global_alpha(f64::from(shape.alpha));
        context.begin_path();
        for [x, y] in shape.points {
            context.line_to(f64::from(x), f64::from(y));
        }
        if shape.closed {
            context.close_path();
        }
        if shape.width == 0.0 {
            context.fill();
        } else {
            context.set_line_width(f64::from(shape.width));
            context.stroke();
        }
    }
    Some(())
}
