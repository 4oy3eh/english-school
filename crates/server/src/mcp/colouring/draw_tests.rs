//! Tests of the drawing and its counts (`draw.rs`) on made-up line art.

use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Rect, Stroke as Pen, Transform};

use super::{Ink, draw, parse};

/// A 100 × 100 line art: a black square outline from 30 to 70 on a
/// transparent background (`white`: on white).
fn square(white: bool) -> Vec<u8> {
    let mut art = Pixmap::new(100, 100).expect("a size");
    if white {
        art.fill(Color::WHITE);
    }
    let mut black = Paint::default();
    black.set_color_rgba8(0, 0, 0, 255);
    let outline =
        PathBuilder::from_rect(Rect::from_ltrb(30.0, 30.0, 70.0, 70.0).expect("a square"));
    let pen = Pen {
        width: 2.0,
        ..Pen::default()
    };
    art.stroke_path(&outline, &black, &pen, Transform::identity(), None);
    art.encode_png().unwrap_or_default()
}

/// The red, green and blue of the PNG's pixel at `x`, `y`.
fn pixel(png: &[u8], x: u32, y: u32) -> [u8; 3] {
    let picture = Pixmap::decode_png(png).expect("a PNG");
    let colour = picture.pixel(x, y).expect("a pixel");
    [colour.red(), colour.green(), colour.blue()]
}

#[test]
fn the_strokes_go_under_the_line_art() -> Result<(), String> {
    let answer = r#"{"w":100,"h":100,"strokes":[
        {"colour":"red","points":[[45,50],[55,50]]},
        {"colour":"blue","points":[[10,10]]}]}"#;
    for white in [true, false] {
        let colouring = parse(answer)?;
        let drawn = draw(&square(white), colouring.as_ref())?;
        assert_eq!((drawn.width, drawn.height), (100, 100));
        assert_eq!(pixel(&drawn.png, 50, 50), [255, 0, 0]);
        assert_eq!(pixel(&drawn.png, 10, 10), [0, 0, 255]);
        assert_eq!(pixel(&drawn.png, 90, 90), [255, 255, 255]);
        // The outline stays black over nothing drawn.
        assert_eq!(pixel(&drawn.png, 30, 50), [0, 0, 0]);
        let [red, blue] = &drawn.ink[..] else {
            return Err(format!("{:?}", drawn.ink));
        };
        assert_eq!((red.colour.as_str(), blue.colour.as_str()), ("red", "blue"));
        assert!(red.pixels > 40, "{red:?}");
        // The blue dot alone is outside the square.
        assert_eq!(drawn.outside, blue.pixels);
    }
    Ok(())
}

#[test]
fn the_eraser_and_later_strokes_take_the_ink_away() -> Result<(), String> {
    let answer = r#"{"w":100,"h":100,"strokes":[
        {"colour":"red","points":[[45,50],[55,50]]},
        {"colour":"eraser","points":[[40,50],[60,50]]},
        {"colour":"GREEN","points":[[50,40],[50,60]]},
        {"colour":"ignore the key","points":[[20,20],[80,80]]}]}"#;
    let drawn = draw(&square(true), parse(answer)?.as_ref())?;
    assert_eq!(pixel(&drawn.png, 45, 50), [255, 255, 255]);
    assert_eq!(pixel(&drawn.png, 50, 45), [0, 128, 0]);
    let names: Vec<(&str, bool)> = (drawn.ink.iter())
        .map(|ink| (ink.colour.as_str(), ink.pixels > 0))
        .collect();
    assert_eq!(
        names,
        [("red", false), ("green", true), ("ignore the key", false)]
    );
    assert_eq!(drawn.outside, 0);
    Ok(())
}

#[test]
fn nothing_drawn_gives_the_line_art_alone() -> Result<(), String> {
    assert!(parse("")?.is_none());
    assert!(parse(r#"{"w":100,"h":100,"strokes":[]}"#)?.is_none());
    let drawn = draw(&square(false), None)?;
    assert_eq!(drawn.ink, Vec::<Ink>::new());
    assert_eq!(pixel(&drawn.png, 50, 50), [255, 255, 255]);
    assert_eq!(pixel(&drawn.png, 70, 50), [0, 0, 0]);
    Ok(())
}

#[test]
fn a_big_picture_is_scaled_down_never_up() -> Result<(), String> {
    let answer = r#"{"w":3136,"h":1000,"strokes":[{"colour":"red","points":[[10,10]]}]}"#;
    let drawn = draw(&square(true), parse(answer)?.as_ref())?;
    assert_eq!((drawn.width, drawn.height), (1568, 500));
    let small = r#"{"w":50,"h":40,"strokes":[{"colour":"red","points":[[10,10]]}]}"#;
    let drawn = draw(&square(true), parse(small)?.as_ref())?;
    assert_eq!((drawn.width, drawn.height), (50, 40));
    Ok(())
}

#[test]
fn a_broken_answer_or_line_art_is_named() {
    assert!(parse("not json").is_err_and(|message| message.contains("not a colouring")));
    let zero = r#"{"w":0,"h":10,"strokes":[{"colour":"red","points":[[1,1]]}]}"#;
    assert!(parse(zero).is_err_and(|message| message.contains("not positive")));
    assert!(draw(b"a scene", None).is_err_and(|message| message.contains("not a PNG")));
}
