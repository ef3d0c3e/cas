//! The session on arbitrary text (CAS-121): running it never panics, every
//! output and message lies within the text on character boundaries, and
//! every result it shows in input form parses and lowers without errors.
//!
//! Each input runs with small limits, and a watchdog interrupts it after
//! 100 ms and then every millisecond: a program can branch without end,
//! which no limit stops (CAS-DOC-4 R8). Since CAS-692 the first interrupt
//! ends the whole run: a run never clears the flag, and the statements after
//! the interrupted one do not run (the watchdog's repeats change nothing).
//! Until CAS-690 the first wait was a second and the repeat 10 ms: inputs
//! that ran into them kept the seed pass past FUZZ_TIME.
#![no_main]

use std::ops::Range;
use std::sync::mpsc;
use std::sync::LazyLock; // TEMP T10 trace (CAS-719 context): remove after the replay
use std::time::{Duration, Instant};

use cas_core::Limits;
use cas_lang::{Session, Shown, lower, parse};
use libfuzzer_sys::fuzz_target;

fn within(text: &str, range: &Range<usize>) -> bool {
    range.start <= range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end)
}

// TEMP T10 trace (CAS-719 context): remove after the replay. With CAS_LTIME
// set, each input prints `LTOTAL <ms> <p>`, and one taking 20 ms or more also
// `LTIME <ms> <p> <base64 of its first 240 bytes>`; `p` is 1 when the text
// names a plot builtin or option word (names/en.txt, CAS-721 to CAS-726),
// `b` for a ball power input (T1, CAS-719), else 0.
static LTIME: LazyLock<bool> = LazyLock::new(|| std::env::var_os("CAS_LTIME").is_some());

// TEMP T10 trace (CAS-719 context): remove after the replay. Sorted (byte order).
const PLOT_NAMES: &[&str] = &[
    "Axes", "Axis", "Bezier", "Black", "Blue", "Brown", "CapFlatLine", "CapRoundLine",
    "CapSquareLine", "Color", "Colormap", "CrossPoint", "Cyan", "DashDotDotLine",
    "DashDotLine", "DashLine", "Display", "DotPaper", "DrawFunc", "DrawInv", "DrawParm",
    "DrawPol", "DrwCtour", "Filled", "Filled1", "Filled2", "Filled3", "Filled4", "Filled5",
    "Filled6", "Frame2d", "GlOrtho", "GlShowaxes", "GlShownames", "GlX", "GlXAxisColor",
    "GlXAxisName", "GlXAxisUnit", "GlXtick", "GlY", "GlYAxisColor", "GlYAxisName",
    "GlYAxisUnit", "GlYtick", "Gold", "Graph", "Green", "Grey", "GridPaper", "HiddenName",
    "Hsv", "Hsv2Rgb", "ImfPlot", "InvisiblePoint", "Labels", "Legend", "Line", "LineHorz",
    "LinePaper", "LineVert", "LineWidth1", "LineWidth2", "LineWidth3", "LineWidth4",
    "LineWidth5", "LineWidth6", "LineWidth7", "Magenta", "NStep", "Navy", "Olive", "Orange",
    "Ox2dUnitVector", "Ox_2d_unit_vector", "Oy2dUnitVector", "Oy_2d_unit_vector", "Pink",
    "Plot", "PlotArea", "PlotContour", "PlotDensity", "PlotField", "PlotFunc",
    "PlotImplicit", "PlotInequation", "PlotList", "PlotOde", "PlotParam", "PlotPolar",
    "PlotProba", "PlotSeq", "PlotSpectrum", "PlotWav", "PlusPoint", "PointPoint",
    "PointWidth1", "PointWidth2", "PointWidth3", "PointWidth4", "PointWidth5",
    "PointWidth6", "PointWidth7", "Purple", "Quadrant1", "Quadrant2", "Quadrant3",
    "Quadrant4", "Red", "Rgb", "Rgb2Hsv", "Rgb2Xyz", "RhombusPoint", "SolidLine",
    "SquarePoint", "StarPoint", "Style", "TStep", "Teal", "Thickness", "Title",
    "TrianglePaper", "TrianglePoint", "UStep", "Unfactored", "VStep", "Violet", "White",
    "XStep", "Xyz2Rgb", "YStep", "Yellow", "ZStep", "areaplot", "axes", "axis", "bezier",
    "black", "blue", "brown", "cap_flat_line", "cap_round_line", "cap_square_line", "color",
    "colormap", "contourplot", "cross_point", "cyan", "dash_line", "dashdot_line",
    "dashdotdot_line", "densityplot", "display", "dot_paper", "fieldplot", "filled",
    "filled_1", "filled_2", "filled_3", "filled_4", "filled_5", "filled_6", "frame_2d",
    "funcplot", "gl_ortho", "gl_showaxes", "gl_shownames", "gl_x", "gl_x_axis_color",
    "gl_x_axis_name", "gl_x_axis_unit", "gl_xtick", "gl_y", "gl_y_axis_color",
    "gl_y_axis_name", "gl_y_axis_unit", "gl_ytick", "gold", "green", "grey", "grid_paper",
    "hidden_name", "hsv", "hsv2rgb", "imfplot", "implicitplot", "inequationplot",
    "invisible_point", "labels", "legend", "line_paper", "line_width_1", "line_width_2",
    "line_width_3", "line_width_4", "line_width_5", "line_width_6", "line_width_7",
    "listplot", "magenta", "navy", "nstep", "odeplot", "olive", "orange", "paramplot",
    "pink", "plot", "plotarea", "plotcontour", "plotdensity", "plotfield", "plotfunc",
    "plotimf", "plotimplicit", "plotinequation", "plotlist", "plotode", "plotparam",
    "plotpolar", "plotproba", "plotseq", "plotspectrum", "plotwav", "plus_point",
    "point_point", "point_width_1", "point_width_2", "point_width_3", "point_width_4",
    "point_width_5", "point_width_6", "point_width_7", "polarplot", "purple", "quadrant1",
    "quadrant2", "quadrant3", "quadrant4", "red", "rgb", "rgb2hsv", "rgb2xyz",
    "rhombus_point", "seqplot", "solid_line", "square_point", "star_point", "style", "teal",
    "thickness", "title", "triangle_paper", "triangle_point", "tstep", "unfactored",
    "ustep", "violet", "vstep", "white", "xstep", "xyz2rgb", "yellow", "ystep", "zstep",
];

// TEMP T10 trace (CAS-719 context): remove after the replay.
fn names_plot(text: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| PLOT_NAMES.binary_search(&w).is_ok())
}

// TEMP T1 trace (CAS-719): remove after the replay. A decimal ball literal
// (digit, `E` or `e`, digit) and a `^`: a ball power input.
fn ball_power(text: &str) -> bool {
    let b = text.as_bytes();
    b.contains(&b'^')
        && b.windows(3).any(|w| {
            w[0].is_ascii_digit() && (w[1] == b'E' || w[1] == b'e') && w[2].is_ascii_digit()
        })
}

// TEMP T10 trace (CAS-719 context): remove after the replay.
fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fuzz_target!(|data: &[u8]| {
    let start = Instant::now(); // TEMP T10 trace (CAS-719 context): remove after the replay
    let text = String::from_utf8_lossy(data);
    let mut session = Session::new();
    let mut limits = Limits::default();
    limits.recursion = 200;
    limits.iterations = 256;
    limits.match_steps = 20_000;
    limits.number_bits = 1 << 12;
    session.set_limits(limits);
    let interrupt = session.interrupt();
    let (done, finished) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        let mut wait = Duration::from_millis(100); // was from_secs(1) (CAS-690)
        while finished.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Timeout) {
            interrupt.interrupt();
            wait = Duration::from_millis(1); // was from_millis(10) (CAS-690)
        }
    });
    let outputs = session.run(&text);
    for o in &outputs {
        assert!(within(&text, &o.range), "{:?}", o.range);
        for m in &o.messages {
            assert!(within(&text, &m.range), "{m:?}");
            if let Some(fix) = &m.fix {
                assert!(within(&text, &fix.range), "{m:?}");
            }
        }
        if let Some(Shown::Input(result)) = &o.result {
            let parsed = parse(result);
            assert!(
                parsed.errors().is_empty(),
                "{result:?}: {:?}",
                parsed.errors()
            );
            let lowered = lower(&parsed, session.names());
            assert!(
                !lowered.has_errors(),
                "{result:?}: {:?}",
                lowered.diagnostics
            );
        }
    }
    drop(done);
    watchdog.join().unwrap();
    // TEMP T10 trace (CAS-719 context): remove after the replay.
    if *LTIME {
        let ms = start.elapsed().as_millis();
        // TEMP T1 (CAS-719): class `1` plot word first, then `b` ball power, else `0`.
        let p = if names_plot(&text) {
            "1"
        } else if ball_power(&text) {
            "b"
        } else {
            "0"
        };
        if ms >= 20 {
            eprintln!("LTIME {ms} {p} {}", base64(&data[..data.len().min(240)]));
        }
        eprintln!("LTOTAL {ms} {p}");
    }
});
