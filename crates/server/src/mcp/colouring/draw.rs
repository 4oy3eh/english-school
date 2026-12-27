//! A colouring drawn as the student saw it, and its counts. The strokes
//! go on white in their order (the eraser paints white back), then the
//! line art is stretched over the answer's `w × h` and multiplied over
//! them: its white lets the colour through, its lines stay on top, as
//! `PictureStage.tsx` draws it with `mix-blend-multiply`.

use std::collections::VecDeque;

use serde::Deserialize;
use tiny_skia::{
    BlendMode, Color, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint,
    Stroke as Pen, Transform,
};

use super::colours::{ERASER, rgb};

/// Width of a colouring brush, a share of the picture's width
/// (`BRUSH` in `PictureStage.tsx`).
const BRUSH: f32 = 0.045;

/// Longest side of the PNG: Claude's standard vision tier takes it as it
/// is, so the model sees every pixel drawn here.
const MAX_SIDE: f32 = 1568.0;

/// A pixel of the line art (on white) darker than this, in 0–255 of
/// luminance, is a line: a light grey still closes an area.
const LINE_LEVEL: u32 = 160;

/// A colouring answer: `{"w","h","strokes":[{"colour","points"}]}` in
/// picture pixels (`web/src/exam/items/strokes.ts`).
#[derive(Debug, Deserialize)]
pub struct Colouring {
    /// Width of the picture the points are in.
    pub w: f32,
    /// Its height.
    pub h: f32,
    /// The strokes in the order drawn.
    pub strokes: Vec<Stroke>,
}

/// One stroke of a colouring.
#[derive(Debug, Deserialize)]
pub struct Stroke {
    /// A palette colour, `eraser`, or anything a crafted answer holds.
    pub colour: String,
    /// The points `[x, y]`.
    pub points: Vec<[f32; 2]>,
}

/// The colouring in `answer`; `None` when nothing is drawn.
///
/// # Errors
///
/// Says why the answer is not a colouring the page could have saved.
pub fn parse(answer: &str) -> Result<Option<Colouring>, String> {
    if answer.trim().is_empty() {
        return Ok(None);
    }
    let colouring: Colouring = serde_json::from_str(answer)
        .map_err(|error| format!("the answer is not a colouring the page saves: {error}"))?;
    let size_ok = |side: f32| side.is_finite() && side > 0.0;
    if !(size_ok(colouring.w) && size_ok(colouring.h)) {
        return Err("the answer's picture size is not positive".into());
    }
    Ok((!colouring.strokes.is_empty()).then_some(colouring))
}

/// The ink of one colour.
#[derive(Debug, PartialEq)]
pub struct Ink {
    /// The colour as the strokes name it, lower case.
    pub colour: String,
    /// Pixels it covers in the PNG, after later strokes painted over it.
    pub pixels: u64,
}

/// A colouring drawn: the PNG and its counts.
#[derive(Debug)]
pub struct Drawn {
    /// The PNG's bytes.
    pub png: Vec<u8>,
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// Ink per colour, in the order the colours were first used; a colour
    /// a browser cannot draw has 0 pixels.
    pub ink: Vec<Ink>,
    /// Ink pixels reached from the picture's edge without crossing a line.
    pub outside: u64,
}

/// `colouring` (none: the line art alone) under the line art `line_art`
/// (PNG bytes).
///
/// # Errors
///
/// Says why: the line art is not a PNG this can read, or the picture
/// could not be made.
pub fn draw(line_art: &[u8], colouring: Option<&Colouring>) -> Result<Drawn, String> {
    let art = Pixmap::decode_png(line_art)
        .map_err(|error| format!("the line art is not a PNG this tool reads: {error}"))?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a picture's side is far below 2^24 pixels"
    )]
    let (width, height) = colouring.map_or((art.width() as f32, art.height() as f32), |drawn| {
        (drawn.w, drawn.h)
    });
    let scale = (MAX_SIDE / width.max(height)).min(1.0);
    let canvas_side = |side: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded, at least 1 and at most MAX_SIDE"
        )]
        let side = (side * scale).round().clamp(1.0, MAX_SIDE) as u32;
        side
    };
    let (canvas_width, canvas_height) = (canvas_side(width), canvas_side(height));
    let made = || "the picture could not be made".to_owned();
    let mut picture = Pixmap::new(canvas_width, canvas_height).ok_or_else(made)?;
    let mut labels = Pixmap::new(canvas_width, canvas_height).ok_or_else(made)?;
    picture.fill(Color::WHITE);
    let to_canvas =
        Transform::from_scale(to_f32(canvas_width) / width, to_f32(canvas_height) / height);
    let colours = colouring.map_or_else(Vec::new, |drawn| {
        paint_strokes(drawn, width, to_canvas, &mut picture, &mut labels)
    });
    let art_to_canvas = Transform::from_scale(
        to_f32(canvas_width) / to_f32(art.width()),
        to_f32(canvas_height) / to_f32(art.height()),
    );
    let lines = lines_of(&art, art_to_canvas, canvas_width, canvas_height).ok_or_else(made)?;
    multiply(&mut picture, &art, art_to_canvas);
    let (ink, outside) = counts(&labels, &lines, colours, canvas_width);
    let png = picture.encode_png().map_err(|error| error.to_string())?;
    Ok(Drawn {
        png,
        width: canvas_width,
        height: canvas_height,
        ink,
        outside,
    })
}

/// A pixel count or side as a float.
#[expect(
    clippy::cast_precision_loss,
    reason = "a picture's side is far below 2^24 pixels"
)]
const fn to_f32(value: u32) -> f32 {
    value as f32
}

/// Draws the strokes of `colouring` (its width `width`) on `picture`, and
/// on `labels` each pixel's colour as its number (red and green, from 1),
/// without smoothing, for the counts. The colours by number, from 1.
fn paint_strokes(
    colouring: &Colouring,
    width: f32,
    to_canvas: Transform,
    picture: &mut Pixmap,
    labels: &mut Pixmap,
) -> Vec<String> {
    let pen = Pen {
        width: width * BRUSH,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Pen::default()
    };
    let mut colours: Vec<String> = Vec::new();
    for stroke in &colouring.strokes {
        let name = stroke.colour.trim().to_ascii_lowercase();
        let number = colours.iter().position(|known| *known == name).map_or_else(
            || {
                colours.push(name.clone());
                colours.len()
            },
            |index| index + 1,
        );
        let Some(path) = path_of(&stroke.points) else {
            continue;
        };
        let (look, label) = match rgb(&name) {
            Some([red, green, blue]) => (paint(red, green, blue, 255), label_paint(number)),
            None if name == ERASER => (paint(255, 255, 255, 255), clear_paint()),
            None => continue,
        };
        picture.stroke_path(&path, &look, &pen, to_canvas, None);
        labels.stroke_path(&path, &label, &pen, to_canvas, None);
    }
    colours
}

/// The path of a stroke's points; a single point becomes a dot, as
/// `pathOf` in `strokes.ts` makes it.
fn path_of(points: &[[f32; 2]]) -> Option<tiny_skia::Path> {
    let (first, rest) = points.split_first()?;
    let mut builder = PathBuilder::new();
    builder.move_to(first[0], first[1]);
    if rest.is_empty() {
        builder.line_to(first[0] + 0.01, first[1]);
    }
    for point in rest {
        builder.line_to(point[0], point[1]);
    }
    builder.finish()
}

/// A smoothed paint of one colour.
fn paint(red: u8, green: u8, blue: u8, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, alpha);
    paint
}

/// The paint writing colour `number` into the labels: exact, no smoothing.
fn label_paint(number: usize) -> Paint<'static> {
    let [low, high, ..] = number.to_le_bytes();
    let mut paint = paint(low, high, 0, 255);
    paint.anti_alias = false;
    paint.blend_mode = BlendMode::Source;
    paint
}

/// The paint clearing the labels where the eraser went.
fn clear_paint() -> Paint<'static> {
    let mut paint = paint(0, 0, 0, 0);
    paint.anti_alias = false;
    paint.blend_mode = BlendMode::Clear;
    paint
}

/// The line art multiplied over `picture`.
fn multiply(picture: &mut Pixmap, art: &Pixmap, art_to_canvas: Transform) {
    let blend = PixmapPaint {
        blend_mode: BlendMode::Multiply,
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    picture.draw_pixmap(0, 0, art.as_ref(), &blend, art_to_canvas, None);
}

/// Which pixels of the canvas are lines of the line art: the art on white
/// (a transparent background is white on the page), darker than
/// [`LINE_LEVEL`].
fn lines_of(art: &Pixmap, art_to_canvas: Transform, width: u32, height: u32) -> Option<Vec<bool>> {
    let mut on_white = Pixmap::new(width, height)?;
    on_white.fill(Color::WHITE);
    let over = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    on_white.draw_pixmap(0, 0, art.as_ref(), &over, art_to_canvas, None);
    Some(
        (on_white.pixels().iter())
            .map(|pixel| {
                let luminance = 299 * u32::from(pixel.red())
                    + 587 * u32::from(pixel.green())
                    + 114 * u32::from(pixel.blue());
                luminance < LINE_LEVEL * 1000
            })
            .collect(),
    )
}

/// Ink per colour of `colours` from `labels`, and the ink outside every
/// outlined area of `lines`; `width` is the canvas's.
fn counts(labels: &Pixmap, lines: &[bool], colours: Vec<String>, width: u32) -> (Vec<Ink>, u64) {
    let outside = outside_of(lines, width);
    let mut pixels = vec![0_u64; colours.len()];
    let mut ink_outside = 0;
    for (index, label) in labels.pixels().iter().enumerate() {
        if label.alpha() == 0 {
            continue;
        }
        let number = usize::from(label.red()) + 256 * usize::from(label.green());
        if let Some(count) = number.checked_sub(1).and_then(|at| pixels.get_mut(at)) {
            *count += 1;
            ink_outside += u64::from(outside.get(index).copied().unwrap_or(false));
        }
    }
    let ink = colours
        .into_iter()
        .zip(pixels)
        .filter(|(colour, _)| colour != ERASER)
        .map(|(colour, pixels)| Ink { colour, pixels })
        .collect();
    (ink, ink_outside)
}

/// The pixels reached from the canvas's edge without crossing a line
/// (four neighbours): outside every outlined area.
fn outside_of(lines: &[bool], width: u32) -> Vec<bool> {
    let width = width as usize;
    let height = lines.len() / width.max(1);
    let mut outside = vec![false; lines.len()];
    let mut queue = VecDeque::new();
    let edge = (0..width)
        .flat_map(|x| [x, (height.saturating_sub(1)) * width + x])
        .chain((0..height).flat_map(|y| [y * width, y * width + width - 1]));
    for start in edge {
        if lines.get(start) == Some(&false) && !outside[start] {
            outside[start] = true;
            queue.push_back(start);
        }
    }
    while let Some(at) = queue.pop_front() {
        let (x, y) = (at % width, at / width);
        let neighbours = [
            (x > 0).then(|| at - 1),
            (x + 1 < width).then(|| at + 1),
            (y > 0).then(|| at - width),
            (y + 1 < height).then(|| at + width),
        ];
        for next in neighbours.into_iter().flatten() {
            if !lines[next] && !outside[next] {
                outside[next] = true;
                queue.push_back(next);
            }
        }
    }
    outside
}

#[cfg(test)]
#[path = "draw_tests.rs"]
mod tests;
