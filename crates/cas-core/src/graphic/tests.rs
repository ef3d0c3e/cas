//! Tests of the graphics reader and the re-sampling rule (CAS-727,
//! CAS-DOC-63 §6, §7): one graphic per item kind, the view's settings, and
//! the rewritten commands.

use super::{Cap, Line, Mark, Shape, graphics, read, resample, style};
use crate::native::plot::double;
use crate::{Context, Expr, Symbol};

fn parse(text: &str) -> Expr {
    Expr::parse_full_form(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

/// `Graphic[Plot[x], {gl_x = -5 .. 5, gl_y = -1 .. 1}, {item}]`.
fn one(item: &str) -> super::Graphic {
    let g = parse(&format!(
        "Graphic[Plot[x], List[Equation[GlX, Range[-5, 5]], Equation[GlY, Range[-1, 1]]], List[{item}]]"
    ));
    read(&Context::new(), &g).unwrap_or_else(|| panic!("not read: {item}"))
}

/// A double's full form, as `resample` writes the ends.
fn d(x: f64) -> String {
    double(x).full_form().to_string()
}

#[test]
fn curve_with_two_runs() {
    let g =
        one(r#"GraphicCurve[56, "f", List[List[0, Complex[1, 2]], List[Times[3, Power[2, -1]]]]]"#);
    let item = &g.items[0];
    assert_eq!(item.legend.as_deref(), Some("f"));
    assert_eq!(item.style, style(56));
    assert_eq!(
        item.shape,
        Shape::Curve(vec![vec![(0.0, 0.0), (1.0, 2.0)], vec![(1.5, 0.0)]])
    );
}

#[test]
fn point_segment_line_vector() {
    let g = one(r#"GraphicPoint[1, "", Complex[1, -1]]"#);
    assert_eq!(g.items[0].legend, None);
    assert_eq!(g.items[0].shape, Shape::Point((1.0, -1.0)));
    assert_eq!(g.items[0].style.color, "#ff0000");
    let g = one(r#"GraphicSegment[0, "", 0, Complex[1, 1]]"#);
    assert_eq!(g.items[0].shape, Shape::Segment((0.0, 0.0), (1.0, 1.0)));
    let g = one(r#"GraphicLine[0, "", 1, 2]"#);
    assert_eq!(g.items[0].shape, Shape::Line((1.0, 0.0), (2.0, 0.0)));
    let g = one(r#"GraphicVector[0, "v", Complex[0, 1], 3]"#);
    assert_eq!(g.items[0].shape, Shape::Vector((0.0, 1.0), (3.0, 0.0)));
    assert_eq!(g.items[0].legend.as_deref(), Some("v"));
}

#[test]
fn polygon_filled() {
    // filled_3: fill bit and point width bits 4 << 19, opacity 3/7.
    let word = (1 << 30) | (4 << 19) | 4;
    let g = one(&format!(
        r#"GraphicPolygon[{word}, "", List[0, 1, Complex[1, 1]]]"#
    ));
    let item = &g.items[0];
    assert!(item.style.fill);
    assert!((item.style.opacity - 3.0 / 7.0).abs() < 1e-15);
    assert_eq!(item.style.color, "#0000ff");
    assert_eq!(
        item.shape,
        Shape::Polygon(vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)])
    );
}

#[test]
fn text() {
    let g = one(r#"GraphicText[0, "hello", Complex[2, 3]]"#);
    assert_eq!(g.items[0].legend, None);
    assert_eq!(
        g.items[0].shape,
        Shape::Text {
            at: (2.0, 3.0),
            text: "hello".into()
        }
    );
}

#[test]
fn cells_with_colors() {
    let g = one(
        r#"GraphicCells[1073742080, "", List[List[0, 1, 0, 1], List[1, 2, 0, 1]], List[List[2, 3, 0, 1]], List[1, 4]]"#,
    );
    assert_eq!(
        g.items[0].shape,
        Shape::Cells {
            decided: vec![[0.0, 1.0, 0.0, 1.0], [1.0, 2.0, 0.0, 1.0]],
            undecided: vec![[2.0, 3.0, 0.0, 1.0]],
            colors: Some(vec!["#ff0000".into(), "#0000ff".into()]),
        }
    );
    let g = one(r#"GraphicCells[0, "", List[], List[List[0, 1, 0, 1]], List[]]"#);
    let Shape::Cells { colors, .. } = &g.items[0].shape else {
        panic!("not cells");
    };
    assert_eq!(*colors, None);
}

#[test]
fn view_settings() {
    let g = parse(
        r#"Graphic[Plot[x], List[Equation[GlX, Range[-2, Pi]], Equation[GlY, Range[Times[-1, Power[2, -1]], 1]], Equation[Title, "t"], Equation[Axes, 0], Equation[GlOrtho, 1], Equation[Labels, List["u", "v"]], Equation[GlXtick, 2], Equation[GlShownames, True], Equation[GlXAxisUnit, 3], Equation[GlXAxisColor, Red], Equation[GlYAxisName, "w"]], List[]]"#,
    );
    let v = read(&Context::new(), &g).expect("read").view;
    assert_eq!(v.x.0, -2.0);
    assert!((v.x.1 - std::f64::consts::PI).abs() < 1e-15);
    assert_eq!(v.y, (-0.5, 1.0));
    assert_eq!(v.title.as_deref(), Some("t"));
    assert!(!v.axes);
    assert!(v.ortho);
    assert!(v.shownames);
    assert_eq!(v.labels, Some(("u".into(), "v".into())));
    assert_eq!(v.xtick, Some(2.0));
    assert_eq!(v.ytick, None);
    assert_eq!(v.axis_unit, [Some(3.0), None]);
    assert_eq!(v.axis_color, [Some("#ff0000".into()), None]);
    assert_eq!(v.axis_name, [None, Some("w".into())]);
    // Defaults.
    let v = one(r#"GraphicPoint[0, "", 0]"#).view;
    assert!(v.axes && !v.ortho && !v.shownames);
    assert_eq!(v.title, None);
    assert_eq!((v.ztick, v.quaternion, v.texture), (None, None, None));
}

/// The 3D view settings (CAS-739, §13.3); a quaternion of another form
/// keeps its default.
#[test]
fn z_view_settings() {
    let g = parse(
        r#"Graphic[Plot3D[x], List[Equation[GlX, Range[-1, 1]], Equation[GlY, Range[-1, 1]], Equation[GlZ, Range[-2, 2]], Equation[GlZtick, 2], Equation[GlZAxisUnit, 3], Equation[GlZAxisColor, Red], Equation[GlZAxisName, "h"], Equation[GlQuaternion, List[1, 0, 0, Power[2, -1]]], Equation[GlTexture, "t"]], List[]]"#,
    );
    let v = read(&Context::new(), &g).expect("read").view;
    assert_eq!(v.z, Some((-2.0, 2.0)));
    assert_eq!(v.ztick, Some(2.0));
    assert_eq!(v.z_axis_unit, Some(3.0));
    assert_eq!(v.z_axis_color.as_deref(), Some("#ff0000"));
    assert_eq!(v.z_axis_name.as_deref(), Some("h"));
    assert_eq!(v.quaternion, Some([1.0, 0.0, 0.0, 0.5]));
    assert_eq!(v.texture.as_deref(), Some("t"));
    let g = parse(
        r"Graphic[Plot[x], List[Equation[GlX, Range[-1, 1]], Equation[GlY, Range[-1, 1]], Equation[GlQuaternion, List[1, 0]]], List[]]",
    );
    let v = read(&Context::new(), &g).expect("read").view;
    assert_eq!(v.quaternion, None);
}

#[test]
fn not_graphics() {
    let ctx = Context::new();
    assert!(read(&ctx, &parse("Graphic[Plot[x], List[], List[]]")).is_none());
    assert!(read(&ctx, &parse(r#"Graphic[Plot[x], List[Equation[GlX, Range[0, 1]], Equation[GlY, Range[0, 1]]], List[GraphicPoint[0, "", x]]]"#)).is_none());
    let g = parse("Graphic[Plot[x], List[], List[]]");
    assert_eq!(graphics(&g).map(|v| v.len()), Some(1));
    let l = Expr::call(Symbol::LIST, [g.clone(), g.clone()]);
    assert_eq!(graphics(&l).map(|v| v.len()), Some(2));
    assert!(graphics(&parse("List[]")).is_none());
    assert!(graphics(&Expr::call(Symbol::LIST, [g, Expr::from(1)])).is_none());
}

#[test]
fn style_names() {
    let s = style((3 << 22) | (6 << 25));
    assert_eq!(s.line, Line::DashDot);
    assert_eq!(s.line.name(), "dashdot");
    assert_eq!(s.cap, None);
    assert_eq!(s.point, Mark::Star);
    assert_eq!(s.point.name(), "star");
    let s = style(6 << 22);
    assert_eq!(s.line.name(), "solid");
    assert_eq!(s.cap.map(Cap::name), Some("round"));
}

/// The rhs of the option `key` in `e`'s arguments, evaluated.
fn option(e: &Expr, key: &str) -> Expr {
    let ctx = Context::new();
    let a = e
        .args()
        .iter()
        .find(|a| a.args().first().and_then(Expr::as_symbol).map(Symbol::name) == Some(key))
        .unwrap_or_else(|| panic!("no {key} in {e:?}"));
    ctx.eval(&a.args()[1]).expect("eval")
}

#[test]
fn resample_plotfunc_with_xstep() {
    let c = parse(
        "PlotFunc[Sin[x], Equation[x, Range[-2, 2]], Equation[XStep, Times[1, Power[10, -1]]]]",
    );
    let r = resample(&c, (0.0, 1.0), None, None);
    assert_eq!(
        r.args()[..2],
        parse(&format!(
            "PlotFunc[Sin[x], Equation[x, Range[{}, {}]]]",
            d(0.0),
            d(1.0)
        ))
        .args()[..]
    );
    assert_eq!(r.args().len(), 3);
    assert_eq!(option(&r, "NStep"), Expr::from(40));
}

#[test]
fn resample_plotfunc_default_variable() {
    let c = parse("PlotFunc[Sin[x], Equation[GlX, Range[-1, 1]]]");
    let r = resample(&c, (-3.0, 3.0), None, None);
    let expected = format!(
        "PlotFunc[Sin[x], Equation[x, Range[{}, {}]]]",
        d(-3.0),
        d(3.0)
    );
    assert_eq!(r, parse(&expected));
    // `x, a, b` and a second range.
    let c = parse("Plot[x, x, -1, 1, Equation[y, Range[0, 1]]]");
    let r = resample(&c, (-3.0, 3.0), None, None);
    let expected = format!(
        "Plot[x, Equation[x, Range[{}, {}]], Equation[y, Range[0, 1]]]",
        d(-3.0),
        d(3.0)
    );
    assert_eq!(r, parse(&expected));
}

#[test]
fn resample_y_none_and_some() {
    let c = parse("PlotFunc[x, Equation[x, Range[0, 1]], Equation[GlY, Range[0, 1]]]");
    let r = resample(&c, (0.0, 2.0), None, None);
    let expected = format!(
        "PlotFunc[x, Equation[x, Range[{}, {}]], Equation[GlY, Range[0, 1]]]",
        d(0.0),
        d(2.0)
    );
    assert_eq!(r, parse(&expected));
    let r = resample(&c, (0.0, 2.0), Some((-1.0, 1.0)), None);
    let expected = format!(
        "PlotFunc[x, Equation[x, Range[{}, {}]], Equation[GlY, Range[{}, {}]]]",
        d(0.0),
        d(2.0),
        d(-1.0),
        d(1.0)
    );
    assert_eq!(r, parse(&expected));
}

#[test]
fn resample_plotimplicit() {
    let c = parse("PlotImplicit[Plus[x, y], x, y]");
    let r = resample(&c, (0.0, 1.0), None, None);
    let expected = format!(
        "PlotImplicit[Plus[x, y], Equation[x, Range[{}, {}]], y]",
        d(0.0),
        d(1.0)
    );
    assert_eq!(r, parse(&expected));
    let c = parse(
        "PlotImplicit[Plus[x, y], List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], Equation[XStep, 1]]",
    );
    let r = resample(&c, (0.0, 1.0), Some((2.0, 3.0)), None);
    let expected = format!(
        "List[Equation[x, Range[{}, {}]], Equation[y, Range[{}, {}]]]",
        d(0.0),
        d(1.0),
        d(2.0),
        d(3.0)
    );
    assert_eq!(r.args()[1], parse(&expected));
    // The finest cell scaled with the width: 1 * (1 - 0)/(1 - (-1)).
    let step = option(&r, "XStep");
    assert_eq!(super::real(&Context::new(), &step), Some(0.5));
}

#[test]
fn resample_plotparam_view_only() {
    let c = parse(
        "PlotParam[Plus[t, Times[I, t]], Equation[t, Range[0, 1]], Equation[GlX, Range[0, 1]]]",
    );
    let r = resample(&c, (-2.0, 2.0), None, None);
    let expected = format!(
        "PlotParam[Plus[t, Times[I, t]], Equation[t, Range[0, 1]], Equation[GlX, Range[{}, {}]]]",
        d(-2.0),
        d(2.0)
    );
    assert_eq!(r, parse(&expected));
    let r = resample(&c, (-2.0, 2.0), Some((0.0, 1.0)), None);
    assert_eq!(r.args().len(), 4);
    assert_eq!(
        r.args()[3],
        parse(&format!("Equation[GlY, Range[{}, {}]]", d(0.0), d(1.0)))
    );
}

#[test]
fn surface_with_a_hole() {
    let g = parse(
        "Graphic[Plot3D[Times[x, y], x, y], List[Equation[GlX, Range[-1, 1]], Equation[GlY, Range[-1, 1]], Equation[GlZ, Range[-2, 2]]], List[GraphicSurface[56, \"\", List[List[-1, 1], List[-1, 1]], List[List[List[-1, -1, 1], List[-1, 1, -1]], List[List[1, -1, -1], Null]], List[0, 0]]]]",
    );
    let g = read(&Context::new(), &g).expect("read");
    assert_eq!(g.view.z, Some((-2.0, 2.0)));
    let Shape::Surface {
        ranges,
        rows,
        holes,
    } = &g.items[0].shape
    else {
        panic!("not a surface: {:?}", g.items[0].shape);
    };
    assert_eq!(*ranges, [(-1.0, 1.0), (-1.0, 1.0)]);
    assert_eq!(rows[0][1], Some((-1.0, 1.0, -1.0)));
    assert_eq!(rows[1][1], None);
    assert_eq!(*holes, vec![(0, 0)]);
}

#[test]
fn resample_plot3d() {
    let c = parse("Plot3D[Times[x, y], Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]]");
    let r = resample(&c, (0.0, 1.0), Some((2.0, 3.0)), None);
    let expected = format!(
        "Plot3D[Times[x, y], Equation[x, Range[{}, {}]], Equation[y, Range[{}, {}]]]",
        d(0.0),
        d(1.0),
        d(2.0),
        d(3.0)
    );
    assert_eq!(r, parse(&expected));
    // plotfunc's surface form rewrites both variables of its list.
    let c = parse("PlotFunc[Times[x, y], List[x, y]]");
    let r = resample(&c, (0.0, 1.0), Some((2.0, 3.0)), None);
    let expected = format!(
        "List[Equation[x, Range[{}, {}]], Equation[y, Range[{}, {}]]]",
        d(0.0),
        d(1.0),
        d(2.0),
        d(3.0)
    );
    assert_eq!(r.args()[1], parse(&expected));
    // The parametric form's u and v are no window: the view only.
    let c =
        parse("Plot3D[List[u, v, Plus[u, v]], Equation[u, Range[0, 1]], Equation[v, Range[0, 1]]]");
    let r = resample(&c, (-2.0, 2.0), None, None);
    let expected = format!(
        "Plot3D[List[u, v, Plus[u, v]], Equation[u, Range[0, 1]], Equation[v, Range[0, 1]], Equation[GlX, Range[{}, {}]]]",
        d(-2.0),
        d(2.0)
    );
    assert_eq!(r, parse(&expected));
}

/// The 3D items (CAS-DOC-63 §13.2): a space curve's runs (a sample that is
/// not three numbers dropped, an emptied run dropped), a segment and a
/// vector between `{x, y, z}` points; a 2D point there is not read.
#[test]
fn space_curve_segment_vector() {
    let g = one(
        r#"GraphicCurve3D[56, "", List[List[List[0, 1, 2], Null, List[1, Times[3, Power[2, -1]], -1]], List[Null]]]"#,
    );
    assert_eq!(
        g.items[0].shape,
        Shape::Curve3D(vec![vec![(0.0, 1.0, 2.0), (1.0, 1.5, -1.0)]])
    );
    let g = one(r#"GraphicSegment3D[56, "", List[0, 0, 0], List[1, 0, 0]]"#);
    assert_eq!(
        g.items[0].shape,
        Shape::Segment3D((0.0, 0.0, 0.0), (1.0, 0.0, 0.0))
    );
    let g = one(r#"GraphicVector3D[131076, "z", List[0, 0, 0], List[0, 0, 1]]"#);
    assert_eq!(
        g.items[0].shape,
        Shape::Vector3D((0.0, 0.0, 0.0), (0.0, 0.0, 1.0))
    );
    assert_eq!(g.items[0].legend.as_deref(), Some("z"));
    let g = parse(
        "Graphic[Frame3d[], List[Equation[GlX, Range[0, 1]], Equation[GlY, Range[0, 1]]], \
         List[GraphicVector3D[56, \"\", List[0, 0, 0], Complex[1, 1]]]]",
    );
    assert!(read(&Context::new(), &g).is_none());
}

#[test]
fn resample_frame_3d_view_only() {
    let c = parse("Frame3d[]");
    let r = resample(&c, (-2.0, 2.0), None, None);
    let expected = format!("Frame3d[Equation[GlX, Range[{}, {}]]]", d(-2.0), d(2.0));
    assert_eq!(r, parse(&expected));
}

/// pie's sector (`GraphicArc`, stats.rs): centre a number, radius, angles;
/// not 3D.
#[test]
fn arc() {
    let g = one(r#"GraphicArc[1073741825, "", Complex[1, 2], 1, 0, Times[3, Power[2, -1]]]"#);
    assert_eq!(
        g.items[0].shape,
        Shape::Arc {
            center: (1.0, 2.0),
            radius: 1.0,
            angles: (0.0, 1.5),
        }
    );
    assert!(g.items[0].style.fill);
    assert!(!g.is_3d());
}

/// `axes` an integer other than 0 and 1 is also `axes_mode`.
#[test]
fn axes_mode() {
    let view = |axes: &str| {
        let g = parse(&format!(
            "Graphic[Pie[List[1]], List[Equation[GlX, Range[0, 1]], Equation[GlY, Range[0, 1]], Equation[Axes, {axes}]], List[]]"
        ));
        read(&Context::new(), &g).expect("read").view
    };
    let v = view("3");
    assert!(v.axes);
    assert_eq!(v.axes_mode, Some(3));
    let v = view("0");
    assert!(!v.axes);
    assert_eq!(v.axes_mode, None);
    assert_eq!(view("1").axes_mode, None);
    assert_eq!(view("True").axes_mode, None);
    assert_eq!(one(r#"GraphicPoint[0, "", 0]"#).view.axes_mode, None);
}

/// A surface whose rows differ in length is not read; one that is read is
/// 3D.
#[test]
fn ragged_surface_refused() {
    let surface = |rows: &str| {
        parse(&format!(
            "Graphic[Plot3D[x], List[Equation[GlX, Range[0, 1]], Equation[GlY, Range[0, 1]]], List[GraphicSurface[56, \"\", List[List[0, 1], List[0, 1]], {rows}, List[]]]]"
        ))
    };
    let ctx = Context::new();
    let ragged = surface("List[List[List[0, 0, 0], List[1, 0, 0]], List[List[0, 1, 0]]]");
    assert!(read(&ctx, &ragged).is_none());
    let even =
        surface("List[List[List[0, 0, 0], List[1, 0, 0]], List[List[0, 1, 0], List[1, 1, 1]]]");
    assert!(read(&ctx, &even).expect("read").is_3d());
}

/// `z` given sets `gl_z` replacing any, after the rule; the sampling
/// variables and `z = e .. f` stay.
#[test]
fn resample_z() {
    let c = parse(
        "Plot3D[Times[x, y], Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]], Equation[z, Range[-1, 1]], Equation[GlZ, Range[0, 1]]]",
    );
    let r = resample(&c, (0.0, 1.0), Some((2.0, 3.0)), Some((-4.0, 4.0)));
    let expected = format!(
        "Plot3D[Times[x, y], Equation[x, Range[{}, {}]], Equation[y, Range[{}, {}]], Equation[z, Range[-1, 1]], Equation[GlZ, Range[{}, {}]]]",
        d(0.0),
        d(1.0),
        d(2.0),
        d(3.0),
        d(-4.0),
        d(4.0)
    );
    assert_eq!(r, parse(&expected));
    // None keeps the command's own.
    let r = resample(&c, (0.0, 1.0), None, None);
    assert_eq!(r.args()[4], parse("Equation[GlZ, Range[0, 1]]"));
    // A view-only command gets it too.
    let r = resample(&parse("Frame3d[]"), (-2.0, 2.0), None, Some((0.0, 1.0)));
    let expected = format!(
        "Frame3d[Equation[GlX, Range[{}, {}]], Equation[GlZ, Range[{}, {}]]]",
        d(-2.0),
        d(2.0),
        d(0.0),
        d(1.0)
    );
    assert_eq!(r, parse(&expected));
}
