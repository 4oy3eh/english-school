//! The answer key of a drawing item: where the ink should go ("draw what is
//! missing") or which lines should divide a square. Coordinates are
//! fractions of the picture: (0, 0) is its top left, (1, 1) its bottom
//! right. Marking by these keys comes with the grading step; here they are
//! read, checked on import and drawn in the teacher's preview.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// A point as `[x, y]`; the API describes it as a list of two numbers.
pub type Point = [f64; 2];

/// What a drawing asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DrawingMode {
    /// Draw what is missing inside marked zones of the picture.
    Region,
    /// Divide a square with lines.
    Lines,
}

/// A zone of a picture the ink should fall into.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Zone {
    /// A rectangle.
    Rect {
        /// Left edge.
        x: f64,
        /// Top edge.
        y: f64,
        /// Width.
        w: f64,
        /// Height.
        h: f64,
    },
    /// A polygon of 3 to 200 points.
    Polygon {
        /// The corners in order.
        #[schema(value_type = Vec<Vec<f64>>)]
        points: Vec<Point>,
    },
}

/// Where the square of a "divide the square" item sits on the picture.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SquareBox {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

/// A straight line inside the square, in the square's own fractions.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Segment {
    /// One end.
    #[schema(value_type = Vec<f64>)]
    pub a: Point,
    /// The other end.
    #[schema(value_type = Vec<f64>)]
    pub b: Point,
}

/// The answer key of a drawing, with the tolerances of its marking.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum DrawingTarget {
    /// The ink must fall mostly inside the zones.
    Region {
        /// The zones, 1 to 20.
        zones: Vec<Zone>,
        /// Least ink, in picture widths.
        #[serde(default = "min_ink")]
        #[schema(required = true)]
        min_ink: f64,
        /// Least share of the ink inside the zones.
        #[serde(default = "min_inside_ratio")]
        #[schema(required = true)]
        min_inside_ratio: f64,
        /// How far the zones are widened, in picture widths.
        #[serde(default = "margin")]
        #[schema(required = true)]
        margin: f64,
        /// Every zone must get some ink.
        #[serde(default = "yes")]
        #[schema(required = true)]
        require_all_zones: bool,
    },
    /// The strokes must repeat the segments.
    Lines {
        /// Where the square is on the picture.
        square: SquareBox,
        /// The lines to draw, 1 to 50.
        segments: Vec<Segment>,
        /// Allowed distance, in sides of the square.
        #[serde(default = "tolerance")]
        #[schema(required = true)]
        tolerance: f64,
        /// A turned or mirrored answer counts too.
        #[serde(default = "yes")]
        #[schema(required = true)]
        allow_transforms: bool,
        /// Ink on the printed border is ignored.
        #[serde(default = "yes")]
        #[schema(required = true)]
        ignore_border: bool,
    },
}

/// Default least ink of a region drawing.
const fn min_ink() -> f64 {
    0.05
}

/// Default share of the ink inside the zones.
const fn min_inside_ratio() -> f64 {
    0.7
}

/// Default widening of the zones.
const fn margin() -> f64 {
    0.02
}

/// Default distance allowed from a segment.
const fn tolerance() -> f64 {
    0.08
}

/// `true`, as a serde default.
const fn yes() -> bool {
    true
}

impl DrawingTarget {
    /// The mode this key is for.
    #[must_use]
    pub const fn mode(&self) -> DrawingMode {
        match self {
            Self::Region { .. } => DrawingMode::Region,
            Self::Lines { .. } => DrawingMode::Lines,
        }
    }

    /// Checks the counts and that every coordinate lies on the picture.
    ///
    /// # Errors
    ///
    /// Names the first problem found.
    pub fn check(&self) -> Result<(), String> {
        match self {
            Self::Region { zones, .. } => {
                if !(1..=20).contains(&zones.len()) {
                    return Err("a drawing needs 1 to 20 zones".into());
                }
                zones.iter().try_for_each(Zone::check)
            }
            Self::Lines {
                square, segments, ..
            } => {
                if !(1..=50).contains(&segments.len()) {
                    return Err("a drawing needs 1 to 50 segments".into());
                }
                check_box(square.x, square.y, square.w, square.h)?;
                let ends = segments.iter().flat_map(|segment| [segment.a, segment.b]);
                check_points(ends)
            }
        }
    }
}

impl Zone {
    /// Checks that the zone lies on the picture.
    fn check(&self) -> Result<(), String> {
        match self {
            Self::Rect { x, y, w, h } => check_box(*x, *y, *w, *h),
            Self::Polygon { points } => {
                if !(3..=200).contains(&points.len()) {
                    return Err("a polygon zone needs 3 to 200 points".into());
                }
                check_points(points.iter().copied())
            }
        }
    }
}

/// A box with its corner on the picture and a size above 0 and at most 1.
fn check_box(x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    check_points([[x, y]])?;
    let size = 0.0..=1.0;
    if w > 0.0 && h > 0.0 && size.contains(&w) && size.contains(&h) {
        Ok(())
    } else {
        Err("a box of a drawing needs a size above 0 and at most 1".into())
    }
}

/// Every coordinate between 0 and 1.
fn check_points(points: impl IntoIterator<Item = Point>) -> Result<(), String> {
    let unit = 0.0..=1.0;
    if points
        .into_iter()
        .flatten()
        .all(|value| unit.contains(&value))
    {
        Ok(())
    } else {
        Err("a drawing's coordinates must lie between 0 and 1".into())
    }
}

#[cfg(test)]
mod tests {
    use super::{DrawingMode, DrawingTarget};
    use serde_json::json;

    #[test]
    fn a_target_gets_its_defaults_and_mode() -> Result<(), serde_json::Error> {
        let target: DrawingTarget = serde_json::from_value(json!({
            "mode": "region", "zones": [{ "kind": "rect", "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2 }]
        }))?;
        assert_eq!(target.mode(), DrawingMode::Region);
        assert_eq!(
            serde_json::to_value(&target)?,
            json!({ "mode": "region",
                    "zones": [{ "kind": "rect", "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.2 }],
                    "min_ink": 0.05, "min_inside_ratio": 0.7, "margin": 0.02,
                    "require_all_zones": true })
        );
        assert!(target.check().is_ok());
        Ok(())
    }

    #[test]
    fn a_target_off_the_picture_is_refused() -> Result<(), serde_json::Error> {
        let target: DrawingTarget = serde_json::from_value(json!({
            "mode": "lines", "square": { "x": 0.1, "y": 0.1, "w": 0.5, "h": 0.5 },
            "segments": [{ "a": [0.0, 0.0], "b": [1.5, 1.0] }]
        }))?;
        assert!(target.check().is_err());
        let polygon: DrawingTarget = serde_json::from_value(json!({
            "mode": "region", "zones": [{ "kind": "polygon", "points": [[0.1, 0.1], [0.2, 0.2]] }]
        }))?;
        assert!(polygon.check().is_err());
        Ok(())
    }
}
