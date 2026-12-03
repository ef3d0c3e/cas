//! The graphics of `cas/run` and `cas/plot` (CAS-DOC-63 §6, §7): a decoded
//! graphic as JSON within the number cap, and `cas/plot`'s params.

use cas_core::graphic::{Cap, Graphic, Shape, Style, View};
use lsp_types::{TextDocumentIdentifier, Uri};
use serde_json::{Map, Value, json};

/// The most graphics one statement shows.
pub(crate) const MAX_GRAPHICS: usize = 64;
/// The most numbers one statement's (or one `cas/plot`'s) graphics hold.
const MAX_NUMBERS: usize = 262_144;
/// The most graphics a run keeps for `cas/plot`: ids `0..MAX_KEPT`.
pub(crate) const MAX_KEPT: usize = 256;
/// The most ids one `cas/plot` asks for.
const MAX_IDS: usize = 64;

/// What is left of [`MAX_NUMBERS`] for the graphics of one statement or
/// one `cas/plot`; once an item was cut, every later graphic is empty.
#[derive(Debug)]
pub(crate) struct Budget {
    left: usize,
    cut: bool,
}

impl Budget {
    pub(crate) fn new() -> Budget {
        Budget {
            left: MAX_NUMBERS,
            cut: false,
        }
    }
}

/// `g` as §6's object with `id`: its items while they fit `budget`, the
/// one that would cross it cut at a run or cell boundary, the rest dropped
/// and `truncated` true.
pub(crate) fn json(g: &Graphic, id: Option<usize>, budget: &mut Budget) -> Value {
    let mut items = Vec::new();
    let mut truncated = budget.cut && !g.items.is_empty();
    if !budget.cut {
        for item in &g.items {
            let (fields, whole) = shape(&item.shape, &mut budget.left);
            if let Some(mut fields) = fields {
                fields.insert("style".to_owned(), style(&item.style));
                fields.insert("legend".to_owned(), json!(item.legend));
                items.push(Value::Object(fields));
            }
            if !whole {
                budget.cut = true;
                truncated = true;
                break;
            }
        }
    }
    json!({
        "id": id,
        "view": view(&g.view),
        "items": items,
        "truncated": truncated,
    })
}

/// `cas/plot`'s entry for an id that gave no graphic.
pub(crate) fn failed(id: i64, error: &str) -> Value {
    json!({ "id": id, "error": error })
}

fn pair((x, y): (f64, f64)) -> Value {
    json!([x, y])
}

fn flat(points: &[(f64, f64)]) -> Value {
    Value::Array(
        points
            .iter()
            .flat_map(|&(x, y)| [json!(x), json!(y)])
            .collect(),
    )
}

fn cells(cells: &[[f64; 4]]) -> Value {
    Value::Array(cells.iter().flatten().map(|&x| json!(x)).collect())
}

/// Takes `n` numbers from `left` when they fit.
fn take(left: &mut usize, n: usize) -> bool {
    let fits = n <= *left;
    if fits {
        *left -= n;
    }
    fits
}

/// `shape`'s `kind` and fields within `left` numbers, and whether it fit
/// whole; `None` when nothing of it fits.
fn shape(shape: &Shape, left: &mut usize) -> (Option<Map<String, Value>>, bool) {
    let object = |kind: &str, fields: Value| {
        let mut map = Map::new();
        map.insert("kind".to_owned(), json!(kind));
        if let Value::Object(fields) = fields {
            map.extend(fields);
        }
        Some(map)
    };
    let whole = |left: &mut usize, n: usize, kind: &str, fields: Value| {
        if take(left, n) {
            (object(kind, fields), true)
        } else {
            (None, false)
        }
    };
    match shape {
        Shape::Curve(runs) => {
            let kept = runs.iter().take_while(|r| take(left, 2 * r.len())).count();
            let all = kept == runs.len();
            let runs: Vec<Value> = runs[..kept].iter().map(|r| flat(r)).collect();
            let fields = (all || kept > 0).then(|| object("curve", json!({ "runs": runs })));
            (fields.flatten(), all)
        }
        Shape::Point(at) => whole(left, 2, "point", json!({ "at": pair(*at) })),
        Shape::Segment(a, b) => whole(
            left,
            4,
            "segment",
            json!({ "from": pair(*a), "to": pair(*b) }),
        ),
        Shape::Line(a, b) => whole(left, 4, "line", json!({ "from": pair(*a), "to": pair(*b) })),
        Shape::Vector(a, b) => whole(
            left,
            4,
            "vector",
            json!({ "from": pair(*a), "to": pair(*b) }),
        ),
        Shape::Polygon(points) => whole(
            left,
            2 * points.len(),
            "polygon",
            json!({ "points": flat(points) }),
        ),
        Shape::Text { at, text } => {
            whole(left, 2, "text", json!({ "at": pair(*at), "text": text }))
        }
        Shape::Cells {
            decided,
            undecided,
            colors,
        } => {
            let d = decided.iter().take_while(|_| take(left, 4)).count();
            let u = if d == decided.len() {
                undecided.iter().take_while(|_| take(left, 4)).count()
            } else {
                0
            };
            let all = d == decided.len() && u == undecided.len();
            let colors = colors.as_ref().map(|c| &c[..d.min(c.len())]);
            let fields = (all || d + u > 0).then(|| {
                object(
                    "cells",
                    json!({
                        "decided": cells(&decided[..d]),
                        "undecided": cells(&undecided[..u]),
                        "colors": colors,
                    }),
                )
            });
            (fields.flatten(), all)
        }
        // Surfaces, space curves, 3D segments and vectors and the view's z
        // are serialised by T8 (CAS-DOC-63 §13).
        Shape::Surface { .. } | Shape::Curve3D(_) | Shape::Segment3D(..) | Shape::Vector3D(..) => {
            (None, true)
        }
    }
}

fn style(s: &Style) -> Value {
    json!({
        "color": s.color,
        "lineWidth": s.line_width,
        "line": s.line.name(),
        "cap": s.cap.map(Cap::name),
        "point": s.point.name(),
        "pointWidth": s.point_width,
        "fill": s.fill,
        "opacity": s.opacity,
        "quadrant": s.quadrant,
        "hidden": s.hidden,
    })
}

fn view(v: &View) -> Value {
    json!({
        "x": pair(v.x),
        "y": pair(v.y),
        "axes": v.axes,
        "ortho": v.ortho,
        "title": v.title,
        "labels": v.labels.as_ref().map(|(a, b)| json!([a, b])),
        "xtick": v.xtick,
        "ytick": v.ytick,
        "shownames": v.shownames,
        "axisUnit": v.axis_unit,
        "axisColor": v.axis_color,
        "axisName": v.axis_name,
    })
}

/// The params of `cas/plot` (§7).
#[derive(Debug)]
pub(crate) struct Params {
    pub(crate) uri: Uri,
    pub(crate) version: i32,
    pub(crate) ids: Vec<i64>,
    pub(crate) x: (f64, f64),
    pub(crate) y: Option<(f64, f64)>,
}

/// Reads `{ textDocument: { uri }, version, ids, window: { x, y } }`; a
/// message when they do not fit, when `ids` is empty or holds more than 64,
/// or when a window range is empty or not finite.
pub(crate) fn params(value: Value) -> Result<Params, String> {
    let Value::Object(mut map) = value else {
        return Err("invalid type: expected the params object".to_owned());
    };
    let document = map
        .remove("textDocument")
        .ok_or_else(|| "missing field `textDocument`".to_owned())?;
    let document: TextDocumentIdentifier =
        serde_json::from_value(document).map_err(|e| e.to_string())?;
    let version = map
        .get("version")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| "`version` is not a version".to_owned())?;
    let ids = map
        .get("ids")
        .and_then(Value::as_array)
        .and_then(|ids| ids.iter().map(Value::as_i64).collect::<Option<Vec<_>>>())
        .ok_or_else(|| "`ids` is not a list of integers".to_owned())?;
    if ids.is_empty() || ids.len() > MAX_IDS {
        return Err(format!("`ids` holds 1 to {MAX_IDS} ids"));
    }
    let window = map
        .get("window")
        .ok_or_else(|| "missing field `window`".to_owned())?;
    let x = range(&window["x"]).ok_or_else(|| "`window.x` is not a range".to_owned())?;
    let y = match &window["y"] {
        Value::Null => None,
        y => Some(range(y).ok_or_else(|| "`window.y` is not a range".to_owned())?),
    };
    Ok(Params {
        uri: document.uri,
        version,
        ids,
        x,
        y,
    })
}

/// `[a, b]`, finite with `a < b`.
fn range(value: &Value) -> Option<(f64, f64)> {
    match value.as_array()?.as_slice() {
        [a, b] => {
            let (a, b) = (a.as_f64()?, b.as_f64()?);
            (a.is_finite() && b.is_finite() && a < b).then_some((a, b))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use cas_core::graphic::{Graphic, Item, Shape, View, style};
    use cas_core::{Expr, Symbol};

    use super::{Budget, MAX_NUMBERS, json};

    fn graphic(shapes: Vec<Shape>) -> Graphic {
        Graphic {
            command: Expr::from(Symbol::NULL),
            view: View {
                x: (0.0, 1.0),
                y: (0.0, 1.0),
                z: None,
                axes: true,
                ortho: false,
                title: None,
                labels: None,
                xtick: None,
                ytick: None,
                shownames: false,
                axis_unit: [None, None],
                axis_color: [None, None],
                axis_name: [None, None],
                ztick: None,
                z_axis_unit: None,
                z_axis_color: None,
                z_axis_name: None,
                quaternion: None,
                texture: None,
            },
            items: shapes
                .into_iter()
                .map(|shape| Item {
                    style: style(0),
                    legend: None,
                    shape,
                })
                .collect(),
        }
    }

    /// A curve over the cap is cut at a run boundary, the next item and the
    /// next graphic dropped.
    #[test]
    fn the_cap_cuts_at_a_run() {
        let run = vec![(0.0, 0.0); MAX_NUMBERS / 4];
        let big = graphic(vec![
            Shape::Curve(vec![run.clone(), run.clone(), run]),
            Shape::Point((1.0, 1.0)),
        ]);
        let mut budget = Budget::new();
        let got = json(&big, Some(0), &mut budget);
        assert_eq!(got["truncated"], true);
        let items = got["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["runs"].as_array().unwrap().len(), 2);
        let next = json(&graphic(vec![Shape::Point((1.0, 1.0))]), None, &mut budget);
        assert_eq!(next["items"], serde_json::json!([]));
        assert_eq!(next["truncated"], true);
        assert_eq!(next["id"], serde_json::Value::Null);
    }
}
