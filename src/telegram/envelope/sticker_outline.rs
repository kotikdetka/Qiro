//! `outline` (`getStickerOutline`): a sticker's silhouette.
use serde_json::Value;

/// A point in the sticker's own pixels.
pub type OutlinePoint = (i32, i32);

/// One step of a closed path, from where the step before it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineStep {
    Line(OutlinePoint),
    Curve {
        from: OutlinePoint,
        to: OutlinePoint,
        end: OutlinePoint,
    },
}

impl OutlineStep {
    pub fn end(&self) -> OutlinePoint {
        match *self {
            Self::Line(end) | Self::Curve { end, .. } => end,
        }
    }
}

/// Closed paths; each starts where its last step ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StickerOutline {
    pub paths: Vec<Vec<OutlineStep>>,
}

fn point(value: &Value, key: &str) -> Option<OutlinePoint> {
    let point = value.get(key)?;
    let axis = |axis: &str| {
        point
            .get(axis)
            .and_then(Value::as_f64)
            .map(|v| v.round() as i32)
    };
    Some((axis("x")?, axis("y")?))
}

fn step(value: &Value) -> Option<OutlineStep> {
    let end = point(value, "end_point")?;
    match value.get("@type")?.as_str()? {
        "vectorPathCommandLine" => Some(OutlineStep::Line(end)),
        "vectorPathCommandCubicBezierCurve" => Some(OutlineStep::Curve {
            from: point(value, "start_control_point")?,
            to: point(value, "end_control_point")?,
            end,
        }),
        _ => None,
    }
}

pub(crate) fn parse_sticker_outline(value: &Value) -> StickerOutline {
    let list = |value: &Value, key: &str| -> Vec<Value> {
        value
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    StickerOutline {
        paths: list(value, "paths")
            .iter()
            .map(|path| {
                list(path, "commands")
                    .iter()
                    .filter_map(step)
                    .collect::<Vec<_>>()
            })
            .filter(|path| !path.is_empty())
            .collect(),
    }
}
