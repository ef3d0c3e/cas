//! Colours (CAS-723, CAS-DOC-63 §1, §6): giac's `rgb`, `hsv`, `rgb2hsv`,
//! `hsv2rgb`, `rgb2xyz`, `xyz2rgb` and `colormap` (misc.cc:10504-10735,
//! plot.cc:17296-17792, L. Marohnić's colormaps), their arithmetic in `f64`
//! as giac's, and the attribute decoder [`style`].
//!
//! A colour is giac's colour index ([`index2rgb`]): below 256 FLTK 1.3's
//! default colormap ([`FLTK`], a copy of
//! <https://github.com/fltk/fltk/blob/branch-1.3/src/fl_cmap.h>; libgiac
//! has no FLTK and fails there, ours decodes it), 256 .. 381 giac's rainbow
//! `arc_en_ciel` (plot.cc:1104-1132), 382 .. 511 unassigned, from 512 an RGB
//! 565 word (`rgb565to888`, misc.cc:9647-9651). A colour word (`red`,
//! [`options::colour`]) is giac's `_INT_COLOR` integer, a plain integer is
//! not: `rgb(red)` is `[255, 0, 0]` (libgiac `undef`), `rgb(1)` is 1.
//!
//! `rgb(r, g, b)` (or a list): integers from 0 (above 255 clamped), or,
//! when one is a double, `floor(255 x + .5)` each; the 565 word `(r >> 3)
//! << 11 | (g >> 2) << 5 | b >> 3`, 2048 added when it is 1 .. 511; a
//! fourth argument 888 gives `r << 16 | g << 8 | b` (65536 added when 1 ..
//! 511), 565 the default, another refused. `rgb(n)`, `n` a machine integer:
//! `n mod 0xffffff` (made nonnegative) below 383 itself, 383 .. 511 `undef`,
//! else its three bytes as above. `rgb("#rrggbb")`: hex pairs as `strtol`
//! reads them, padded or cut to 6 digits; the empty string 56.
//!
//! `hsv(h, s, v)` (or a list): integers (`h mod 360`, `s`, `v` clamped to 0
//! .. 100, scaled to [0, 1]) or reals in [0, 1], through giac's `hsv2rgb`
//! to `rgb`; a colour word gives its `rgb2hsv`. `rgb2hsv([r, g, b])`:
//! integers over 255 or reals in [0, 1]; another argument through `rgb`,
//! an index decoded (black when unassigned), a non-index `undef` (giac's
//! for `rgb2hsv(red)`); the result `[round(360 h), round(100 s), round(100
//! v)]`. `hsv2rgb([h, s, v])`: integers over 360, 100, 100, or reals; in
//! [0, 1]; the result rounded from `255 x`. `round` is giac's `floor(x +
//! .5)` (probed: `hsv2rgb([0, 0, 50])` is `[128, 128, 128]`, `round(-2.5)`
//! -2). The arithmetic is giac's in `gen` doubles ([`kept`]): a double
//! through a `gen` loses its low 5 bits, so `hsv2rgb([0.3, 0.5, 0.7])` is
//! `[107, 178, 89]` (`255*0.7` below 178.5), where `f64` gives 179.
//!
//! `rgb2xyz([r, g, b])`: integers over 255 or doubles, in [0, 1], CIE XYZ
//! under sRGB companding (Bruce Lindbloom's equations) moved from the D65
//! white to E and clamped to [0, 1], doubles as 53-bit balls; a colour word
//! its `rgb`. `xyz2rgb([x, y, z])`: doubles in [0, 1], back to sRGB,
//! rounded from `255 x`. giac takes doubles only there (`[0, 0, 0]` is
//! refused, as giac's).
//!
//! `colormap`: a palette index `(k + 32) << 2` from a name (the 24 of
//! `COLORMAP_NAMES`, `"default"` 0, `"rainbow"` 28) or an index `k` 0 .. 23
//! (`red`, `green`, `blue`, `orange`, `grey` name `reds`, `greens`, `blues`,
//! `oranges`, `greys`); `colormap(map, modifiers…, last)`: modifiers
//! `inv` (`Inverse`, bit 2: the colours' complements) and `reverse`
//! (`Reverse`, bit 1: `t` runs `1 .. 0`), then `n` an integer for `n`
//! colours at `t = i/(n - 1)` (at most 40000, ours), `t` a real in [0, 1]
//! for one, `display` for the drawing, a modifier for the index. A colour at
//! `t`: the palette's 36 entries, the two around `35 t` blended in XYZ, as
//! a 565 word; `"default"` and `"rainbow"` giac's rainbow indices. The
//! drawing: `Graphic[e, {gl_x, gl_y, axes = 0, gl_ortho = 1}, items]`, 200
//! `GraphicPolygon[2^30 + c, "", {A, B, C, D}]` (giac repeats `A` to close;
//! ours is closed implicitly), `A = i + i*y`, `C = i + 1 + i*(y + 12)`,
//! then the name (`"viridis (IR)"` modified) as `GraphicText[7 << 25 | 1 << 29, name, i*(y + 12)]`; a list of maps with
//! `display` stacks them 15 apart (`y = 0, -15, …`); the view the box
//! widened 5% each side. `"discrete"` or `"polychrome"`: the 36 polychrome
//! colours, then a name (`"vivid red"`), a word of names (`"red"`: those
//! holding it), or indices from 0 (a list or the arguments, taken mod 36).
//!
//! Refused where giac errors, the call left with giac's message as a
//! warning; giac's `undef` is `Indeterminate`. Integer results are `Int`.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "giac's int and double conversions: colour components, small integers"
)]

use super::lines::{item, widen, z};
use super::options::{self, Options, ends};
use super::{Native, double, is, is_list, list, real, refuse};
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::symbol::Symbol;

/// giac's `gensizeerr`, `gendimerr` and `gentypeerr` messages.
const SIZE: &str = "Bad Argument Value";
const DIMENSION: &str = "Invalid dimension";
const TYPE: &str = "Bad Argument Type";
const NUMBERS: &str = "Expected a list of three real numbers in [0,1]";
const UNKNOWN: &str = "Unknown colormap";
const INDICES: &str = "Color indices must be integers";
/// Colours of one `colormap` call (ours).
const MAX_COLOURS: i64 = 40000;
/// The palettes' entries, count and first index (plot.cc:17295-17297).
const COLORMAP_SIZE: i64 = 36;
const COLORMAP_COUNT: i64 = 24;
const COLORMAP_OFFSET: i64 = 32;
/// giac's `_FILL_POLYGON`, and the colormap legend's `_POINT_POINT |
/// _QUADRANT3`.
const FILL: i64 = 1 << 30;
const NAME: i64 = 7 << 25 | 1 << 29;

/// FLTK 1.3's default colormap, `0xRRGGBB00` (`fl_cmap.h`).
const FLTK: [u32; 256] = [
    0x0000_0000,
    0xff00_0000,
    0x00ff_0000,
    0xffff_0000,
    0x0000_ff00,
    0xff00_ff00,
    0x00ff_ff00,
    0xffff_ff00,
    0x5555_5500,
    0xc671_7100,
    0x71c6_7100,
    0x8e8e_3800,
    0x7171_c600,
    0x8e38_8e00,
    0x388e_8e00,
    0x0000_8000,
    0xa8a8_9800,
    0xe8e8_d800,
    0x6868_5800,
    0x98a8_a800,
    0xd8e8_e800,
    0x5868_6800,
    0x9c9c_a800,
    0xdcdc_e800,
    0x5c5c_6800,
    0x9ca8_9c00,
    0xdce8_dc00,
    0x5c68_5c00,
    0x9090_9000,
    0xc0c0_c000,
    0x5050_5000,
    0xa0a0_a000,
    0x0000_0000,
    0x0d0d_0d00,
    0x1a1a_1a00,
    0x2626_2600,
    0x3131_3100,
    0x3d3d_3d00,
    0x4848_4800,
    0x5555_5500,
    0x5f5f_5f00,
    0x6a6a_6a00,
    0x7575_7500,
    0x8080_8000,
    0x8a8a_8a00,
    0x9595_9500,
    0xa0a0_a000,
    0xaaaa_aa00,
    0xb5b5_b500,
    0xc0c0_c000,
    0xcbcb_cb00,
    0xd5d5_d500,
    0xe0e0_e000,
    0xeaea_ea00,
    0xf5f5_f500,
    0xffff_ff00,
    0x0000_0000,
    0x0024_0000,
    0x0048_0000,
    0x006d_0000,
    0x0091_0000,
    0x00b6_0000,
    0x00da_0000,
    0x00ff_0000,
    0x3f00_0000,
    0x3f24_0000,
    0x3f48_0000,
    0x3f6d_0000,
    0x3f91_0000,
    0x3fb6_0000,
    0x3fda_0000,
    0x3fff_0000,
    0x7f00_0000,
    0x7f24_0000,
    0x7f48_0000,
    0x7f6d_0000,
    0x7f91_0000,
    0x7fb6_0000,
    0x7fda_0000,
    0x7fff_0000,
    0xbf00_0000,
    0xbf24_0000,
    0xbf48_0000,
    0xbf6d_0000,
    0xbf91_0000,
    0xbfb6_0000,
    0xbfda_0000,
    0xbfff_0000,
    0xff00_0000,
    0xff24_0000,
    0xff48_0000,
    0xff6d_0000,
    0xff91_0000,
    0xffb6_0000,
    0xffda_0000,
    0xffff_0000,
    0x0000_3f00,
    0x0024_3f00,
    0x0048_3f00,
    0x006d_3f00,
    0x0091_3f00,
    0x00b6_3f00,
    0x00da_3f00,
    0x00ff_3f00,
    0x3f00_3f00,
    0x3f24_3f00,
    0x3f48_3f00,
    0x3f6d_3f00,
    0x3f91_3f00,
    0x3fb6_3f00,
    0x3fda_3f00,
    0x3fff_3f00,
    0x7f00_3f00,
    0x7f24_3f00,
    0x7f48_3f00,
    0x7f6d_3f00,
    0x7f91_3f00,
    0x7fb6_3f00,
    0x7fda_3f00,
    0x7fff_3f00,
    0xbf00_3f00,
    0xbf24_3f00,
    0xbf48_3f00,
    0xbf6d_3f00,
    0xbf91_3f00,
    0xbfb6_3f00,
    0xbfda_3f00,
    0xbfff_3f00,
    0xff00_3f00,
    0xff24_3f00,
    0xff48_3f00,
    0xff6d_3f00,
    0xff91_3f00,
    0xffb6_3f00,
    0xffda_3f00,
    0xffff_3f00,
    0x0000_7f00,
    0x0024_7f00,
    0x0048_7f00,
    0x006d_7f00,
    0x0091_7f00,
    0x00b6_7f00,
    0x00da_7f00,
    0x00ff_7f00,
    0x3f00_7f00,
    0x3f24_7f00,
    0x3f48_7f00,
    0x3f6d_7f00,
    0x3f91_7f00,
    0x3fb6_7f00,
    0x3fda_7f00,
    0x3fff_7f00,
    0x7f00_7f00,
    0x7f24_7f00,
    0x7f48_7f00,
    0x7f6d_7f00,
    0x7f91_7f00,
    0x7fb6_7f00,
    0x7fda_7f00,
    0x7fff_7f00,
    0xbf00_7f00,
    0xbf24_7f00,
    0xbf48_7f00,
    0xbf6d_7f00,
    0xbf91_7f00,
    0xbfb6_7f00,
    0xbfda_7f00,
    0xbfff_7f00,
    0xff00_7f00,
    0xff24_7f00,
    0xff48_7f00,
    0xff6d_7f00,
    0xff91_7f00,
    0xffb6_7f00,
    0xffda_7f00,
    0xffff_7f00,
    0x0000_bf00,
    0x0024_bf00,
    0x0048_bf00,
    0x006d_bf00,
    0x0091_bf00,
    0x00b6_bf00,
    0x00da_bf00,
    0x00ff_bf00,
    0x3f00_bf00,
    0x3f24_bf00,
    0x3f48_bf00,
    0x3f6d_bf00,
    0x3f91_bf00,
    0x3fb6_bf00,
    0x3fda_bf00,
    0x3fff_bf00,
    0x7f00_bf00,
    0x7f24_bf00,
    0x7f48_bf00,
    0x7f6d_bf00,
    0x7f91_bf00,
    0x7fb6_bf00,
    0x7fda_bf00,
    0x7fff_bf00,
    0xbf00_bf00,
    0xbf24_bf00,
    0xbf48_bf00,
    0xbf6d_bf00,
    0xbf91_bf00,
    0xbfb6_bf00,
    0xbfda_bf00,
    0xbfff_bf00,
    0xff00_bf00,
    0xff24_bf00,
    0xff48_bf00,
    0xff6d_bf00,
    0xff91_bf00,
    0xffb6_bf00,
    0xffda_bf00,
    0xffff_bf00,
    0x0000_ff00,
    0x0024_ff00,
    0x0048_ff00,
    0x006d_ff00,
    0x0091_ff00,
    0x00b6_ff00,
    0x00da_ff00,
    0x00ff_ff00,
    0x3f00_ff00,
    0x3f24_ff00,
    0x3f48_ff00,
    0x3f6d_ff00,
    0x3f91_ff00,
    0x3fb6_ff00,
    0x3fda_ff00,
    0x3fff_ff00,
    0x7f00_ff00,
    0x7f24_ff00,
    0x7f48_ff00,
    0x7f6d_ff00,
    0x7f91_ff00,
    0x7fb6_ff00,
    0x7fda_ff00,
    0x7fff_ff00,
    0xbf00_ff00,
    0xbf24_ff00,
    0xbf48_ff00,
    0xbf6d_ff00,
    0xbf91_ff00,
    0xbfb6_ff00,
    0xbfda_ff00,
    0xbfff_ff00,
    0xff00_ff00,
    0xff24_ff00,
    0xff48_ff00,
    0xff6d_ff00,
    0xff91_ff00,
    0xffb6_ff00,
    0xffda_ff00,
    0xffff_ff00,
];

/// giac's `builtin_colormaps` (plot.cc:17298-17375), 36 entries each, the
/// polychrome palette last.
const BUILTIN_COLORMAPS: [[u32; 36]; 25] = [
    // magma
    [
        0x00_0004, 0x03_0310, 0x09_071f, 0x11_0c2f, 0x19_103f, 0x23_1151, 0x2e_1162, 0x3b_0f70,
        0x48_1078, 0x53_137d, 0x5f_187f, 0x6a_1c81, 0x75_2181, 0x81_2581, 0x8c_2981, 0x98_2d80,
        0xa4_317e, 0xb0_357b, 0xbc_3978, 0xc7_3e73, 0xd3_436e, 0xde_4968, 0xe7_5263, 0xef_5c5e,
        0xf4_695c, 0xf8_765c, 0xfb_845f, 0xfd_9166, 0xfe_9f6d, 0xfe_ad76, 0xfe_ba80, 0xfe_c88c,
        0xfe_d597, 0xfd_e2a4, 0xfc_efb1, 0xfc_fdbf,
    ],
    // inferno
    [
        0x00_0004, 0x03_0211, 0x0a_0721, 0x12_0a32, 0x1c_0c43, 0x28_0b54, 0x35_0960, 0x42_0a68,
        0x4d_0d6c, 0x5a_106e, 0x65_156e, 0x71_196e, 0x7c_1d6d, 0x88_226a, 0x93_2667, 0x9f_2a63,
        0xaa_2e5e, 0xb6_3458, 0xc0_3a51, 0xcb_404a, 0xd4_4842, 0xdd_513a, 0xe4_5b31, 0xeb_6529,
        0xf1_711f, 0xf5_7d15, 0xf8_8a0b, 0xfb_9706, 0xfc_a50a, 0xfc_b317, 0xfa_c127, 0xf8_cf3a,
        0xf4_dd50, 0xf2_eb6b, 0xf3_f689, 0xfc_ffa4,
    ],
    // plasma
    [
        0x0d_0887, 0x21_068f, 0x2f_0596, 0x3c_049b, 0x48_039f, 0x54_02a3, 0x60_01a6, 0x6a_00a8,
        0x76_01a8, 0x81_04a7, 0x8b_0aa5, 0x95_11a1, 0x9f_199d, 0xa8_2296, 0xb1_2a90, 0xb9_3289,
        0xc1_3b82, 0xc8_437b, 0xce_4b75, 0xd5_536f, 0xdb_5c68, 0xe1_6462, 0xe6_6d5c, 0xeb_7655,
        0xf0_7f4f, 0xf4_8849, 0xf7_9243, 0xfa_9c3c, 0xfc_a636, 0xfd_b130, 0xfe_bc2a, 0xfd_c827,
        0xfb_d324, 0xf8_e025, 0xf4_ed27, 0xf0_f921,
    ],
    // viridis
    [
        0x44_0154, 0x46_0c5f, 0x48_1769, 0x48_2071, 0x48_2979, 0x46_337e, 0x44_3b84, 0x41_4487,
        0x3e_4c8a, 0x3a_548c, 0x36_5c8d, 0x33_638d, 0x30_6a8e, 0x2c_718e, 0x2a_788e, 0x27_7f8e,
        0x24_868e, 0x22_8d8d, 0x20_938c, 0x1f_9a8a, 0x1f_a187, 0x22_a884, 0x28_ae80, 0x32_b67a,
        0x3d_bc74, 0x4a_c16d, 0x59_c864, 0x68_cd5b, 0x7a_d151, 0x8c_d646, 0x9f_da3a, 0xb2_dd2d,
        0xc5_e021, 0xd9_e219, 0xeb_e51b, 0xfd_e725,
    ],
    // jet
    [
        0x00_008e, 0x00_00aa, 0x00_00c6, 0x00_00e3, 0x00_00ff, 0x00_1cff, 0x00_39ff, 0x00_55ff,
        0x00_71ff, 0x00_8eff, 0x00_aaff, 0x00_c6ff, 0x00_e3ff, 0x00_ffff, 0x1c_ffe3, 0x39_ffc6,
        0x55_ffaa, 0x71_ff8e, 0x8e_ff71, 0xaa_ff55, 0xc6_ff39, 0xe3_ff1c, 0xff_ff00, 0xff_e300,
        0xff_c600, 0xff_aa00, 0xff_8e00, 0xff_7100, 0xff_5500, 0xff_3900, 0xff_1c00, 0xff_0000,
        0xe3_0000, 0xc6_0000, 0xaa_0000, 0x8e_0000,
    ],
    // parula
    [
        0x35_2a87, 0x34_349d, 0x31_40b4, 0x20_4eca, 0x11_5bda, 0x08_66de, 0x06_6fde, 0x0d_77da,
        0x11_7ed6, 0x12_85d3, 0x0e_8dd2, 0x09_96d1, 0x07_9dcc, 0x06_a4c8, 0x09_a9c0, 0x0f_aeb8,
        0x1b_b1ae, 0x2a_b5a4, 0x3b_b99b, 0x4f_bb90, 0x64_bd85, 0x78_be7c, 0x8c_be73, 0x9e_be6c,
        0xae_bc65, 0xbe_bb5f, 0xce_ba59, 0xdc_b953, 0xea_ba4b, 0xf7_bc40, 0xfc_c237, 0xfb_cc2e,
        0xf8_d626, 0xf5_e01f, 0xf6_ed16, 0xf9_fb0e,
    ],
    // gnuplot
    [
        0x00_0033, 0x00_004d, 0x00_0067, 0x00_0082, 0x00_009c, 0x00_00b6, 0x00_00d0, 0x00_00eb,
        0x05_00ff, 0x19_00ff, 0x2e_00ff, 0x42_00ff, 0x57_00ff, 0x6b_00ff, 0x7f_00ff, 0x94_08f7,
        0xa8_15ea, 0xbd_22dd, 0xd1_2fd0, 0xe6_3cc3, 0xfa_4ab5, 0xff_57a8, 0xff_649b, 0xff_718e,
        0xff_7e81, 0xff_8b74, 0xff_9867, 0xff_a55a, 0xff_b24d, 0xff_c03f, 0xff_cd32, 0xff_da25,
        0xff_e718, 0xff_f40b, 0xff_ff0e, 0xff_ff60,
    ],
    // cividis
    [
        0x00_204c, 0x00_2558, 0x00_2a64, 0x00_2e6e, 0x00_336e, 0x11_386c, 0x24_3e6b, 0x30_446b,
        0x39_496b, 0x41_4d6b, 0x49_536b, 0x50_586b, 0x57_5d6c, 0x5e_626d, 0x65_6770, 0x6c_6d71,
        0x72_7273, 0x78_7876, 0x7e_7d77, 0x85_8278, 0x8d_8878, 0x95_8f78, 0x9c_9476, 0xa3_9a75,
        0xaa_a073, 0xb2_a571, 0xb9_ac6e, 0xc1_b26b, 0xc9_b869, 0xd1_bf64, 0xd9_c560, 0xe1_cc5a,
        0xea_d355, 0xf2_da4d, 0xfa_e147, 0xff_e945,
    ],
    // cubehelix
    [
        0x00_0000, 0x0b_040c, 0x14_0a1a, 0x19_1129, 0x1b_1a37, 0x1a_2442, 0x18_304a, 0x16_3d4e,
        0x15_4a4e, 0x16_564b, 0x1b_6145, 0x23_6a3e, 0x30_7237, 0x40_7731, 0x54_792f, 0x6a_7b30,
        0x80_7a37, 0x96_7a42, 0xaa_7951, 0xba_7965, 0xc7_7b7b, 0xd0_7e93, 0xd4_84aa, 0xd4_8cbf,
        0xd2_97d2, 0xcd_a3e1, 0xc8_b0eb, 0xc4_bdf1, 0xc1_caf3, 0xc2_d6f3, 0xc6_e1f1, 0xcd_eaef,
        0xd8_f1ef, 0xe4_f7f1, 0xf2_fbf6, 0xff_ffff,
    ],
    // cyclic1
    [
        0x2e_22ea, 0x47_1df0, 0x5f_22f5, 0x76_2df8, 0x8a_35fa, 0xa2_3cfb, 0xbb_42fa, 0xd3_45f9,
        0xe5_4ff4, 0xf1_5eea, 0xf9_74da, 0xfb_8bc6, 0xfc_9fb2, 0xfc_b29d, 0xfc_c486, 0xfb_d46e,
        0xf8_e253, 0xf1_ed37, 0xde_ea22, 0xca_e517, 0xb4_de13, 0x9d_d610, 0x86_cd0e, 0x6d_c50d,
        0x52_bc0d, 0x3c_b21c, 0x35_a633, 0x3b_994f, 0x42_8c6a, 0x41_7e83, 0x3b_6f9c, 0x30_5fb4,
        0x29_4cc7, 0x27_38d9, 0x2c_24e9, 0x2e_22ea,
    ],
    // cyclic2
    [
        0xf9_85f8, 0xfc_79e1, 0xf9_6ac7, 0xf3_59ab, 0xeb_488f, 0xe2_3772, 0xd3_2956, 0xc5_1c3a,
        0xba_1921, 0xb6_230f, 0xb7_3505, 0xbe_4804, 0xc6_5b04, 0xcc_6c05, 0xd1_7e04, 0xd5_9005,
        0xd5_9f0d, 0xd0_aa25, 0xbd_a741, 0xa5_a05c, 0x87_9775, 0x64_8d8b, 0x3f_81a2, 0x23_71b9,
        0x28_5cd0, 0x34_48e4, 0x46_3ff2, 0x5b_43f8, 0x6f_52f9, 0x82_60f9, 0x99_6cfa, 0xb2_74fc,
        0xcc_7cfe, 0xe4_82fd, 0xf7_85f9, 0xf9_85f8,
    ],
    // cyclic3
    [
        0xdf_d5d8, 0xe3_c6c2, 0xe5_b6ab, 0xe4_a290, 0xe1_8d76, 0xdd_785d, 0xd7_6145, 0xd0_4b2e,
        0xcb_391e, 0xcb_381d, 0xcf_472b, 0xd5_5c41, 0xdc_7459, 0xe1_8972, 0xe4_9f8c, 0xe5_b3a7,
        0xe2_c3bf, 0xdd_d1d6, 0xcd_c8de, 0xbc_bde4, 0xa8_ace4, 0x93_9ce5, 0x7e_8be5, 0x62_7ce5,
        0x46_6ee5, 0x28_66e5, 0x29_67e5, 0x49_70e5, 0x66_7ee5, 0x81_8de5, 0x96_9ee5, 0xaa_aee4,
        0xbe_bfe4, 0xce_cbdf, 0xdd_d5da, 0xdf_d5d8,
    ],
    // cyclic4
    [
        0x2d_2d2d, 0x35_3535, 0x3d_3d3d, 0x45_4545, 0x4d_4d4d, 0x55_5555, 0x5e_5e5e, 0x68_6868,
        0x72_7272, 0x7c_7c7c, 0x86_8686, 0x90_9090, 0x9a_9a9a, 0xa3_a3a3, 0xad_adad, 0xb6_b6b6,
        0xc0_c0c0, 0xca_caca, 0xc0_c0c0, 0xb6_b6b6, 0xad_adad, 0xa3_a3a3, 0x9a_9a9a, 0x90_9090,
        0x86_8686, 0x7c_7c7c, 0x71_7171, 0x67_6767, 0x5d_5d5d, 0x54_5454, 0x4c_4c4c, 0x44_4444,
        0x3c_3c3c, 0x34_3434, 0x2d_2d2d, 0x2d_2d2d,
    ],
    // phase
    [
        0xa8_780d, 0xb1_7019, 0xbb_6825, 0xc4_6032, 0xcc_583e, 0xd2_4e4e, 0xd7_435e, 0xdb_3972,
        0xdd_2f87, 0xdc_299d, 0xd7_28b4, 0xd1_2cc8, 0xc7_37d8, 0xbc_43e5, 0xae_4fec, 0x9f_5cf2,
        0x8e_66f1, 0x7e_71f0, 0x69_79e7, 0x55_82de, 0x43_88cf, 0x31_8dc0, 0x25_91b1, 0x1c_93a2,
        0x15_9593, 0x0f_9784, 0x10_9873, 0x1a_9960, 0x2b_984b, 0x45_9633, 0x5f_921f, 0x75_8b15,
        0x89_850d, 0x98_7e0d, 0xa8_780d, 0xa8_780d,
    ],
    // isoluminant
    [
        0x70_d1ff, 0x70_d1f9, 0x71_d2f4, 0x72_d3ef, 0x72_d3ea, 0x73_d4e5, 0x74_d4de, 0x76_d5d8,
        0x77_d5d2, 0x78_d6cc, 0x7b_d6c5, 0x7e_d6bf, 0x80_d6b8, 0x83_d6b1, 0x88_d6ab, 0x8d_d6a4,
        0x93_d59d, 0x98_d597, 0x9e_d491, 0xa5_d28d, 0xad_d189, 0xb4_d084, 0xbb_ce80, 0xc2_cc7e,
        0xc9_ca7c, 0xd0_c879, 0xd7_c677, 0xdd_c477, 0xe3_c277, 0xe9_bf77, 0xef_bd77, 0xf4_bb77,
        0xf6_b87a, 0xf9_b67c, 0xfc_b47e, 0xff_b281,
    ],
    // cubic
    [
        0x78_0085, 0x7c_0599, 0x81_0bae, 0x81_1bc1, 0x7f_31d3, 0x7b_44e4, 0x74_53f0, 0x6e_61fd,
        0x67_70f8, 0x60_7ff3, 0x58_8bea, 0x51_96e0, 0x49_a1d4, 0x40_abc6, 0x38_b5b8, 0x3c_bda8,
        0x41_c598, 0x46_cc87, 0x4b_d277, 0x50_d767, 0x56_dd58, 0x5c_e349, 0x6d_e64c, 0x7f_e94f,
        0x90_eb51, 0xa1_eb54, 0xb1_ec56, 0xbe_ec58, 0xcb_ec59, 0xd3_e45a, 0xdb_dc5b, 0xe3_d25c,
        0xec_c65d, 0xf3_b85d, 0xf6_a75c, 0xf9_965b,
    ],
    // coolwarm
    [
        0x3b_4cc0, 0x43_58ca, 0x4b_64d3, 0x53_70dd, 0x5d_7ce5, 0x67_88ee, 0x71_92f2, 0x7b_9df7,
        0x85_a7fb, 0x8f_b0fd, 0x99_baff, 0xa3_c0fd, 0xad_c7fb, 0xb6_cdf8, 0xbf_d2f3, 0xc9_d7ef,
        0xd1_d9e7, 0xd9_dbe0, 0xe0_dad7, 0xe6_d5cc, 0xed_d1c1, 0xf0_c9b5, 0xf4_c1aa, 0xf6_b99f,
        0xf6_b093, 0xf7_a687, 0xf4_9b7d, 0xf1_9072, 0xed_8467, 0xe7_765d, 0xe2_6953, 0xd9_5949,
        0xd1_4a3e, 0xc8_3635, 0xbe_1d2d, 0xb4_0426,
    ],
    // haline
    [
        0x2a_186c, 0x2c_197d, 0x2d_1d8e, 0x2b_219e, 0x22_2da0, 0x19_399f, 0x11_449a, 0x0e_4c96,
        0x0d_5492, 0x10_5c8f, 0x15_628d, 0x1b_698b, 0x20_6f8a, 0x26_7589, 0x2c_7b88, 0x30_8188,
        0x35_8888, 0x39_8e87, 0x3c_9686, 0x40_9c85, 0x45_a383, 0x4a_aa80, 0x50_b07d, 0x56_b779,
        0x5f_bc73, 0x69_c26e, 0x74_c868, 0x84_cd62, 0x94_d25e, 0xa5_d75c, 0xb6_da60, 0xc6_dd67,
        0xd5_e171, 0xe3_e57e, 0xf0_e98b, 0xfd_ef9a,
    ],
    // blues
    [
        0xf7_fbff, 0xf1_f7fd, 0xeb_f3fb, 0xe5_f0f9, 0xe0_ecf7, 0xda_e8f5, 0xd5_e5f4, 0xcf_e1f2,
        0xca_ddf0, 0xc3_daee, 0xba_d6eb, 0xb1_d2e7, 0xa8_cee4, 0x9f_cae1, 0x93_c4de, 0x88_bedc,
        0x7c_b7d9, 0x70_b1d7, 0x66_aad4, 0x5c_a4d0, 0x53_9ecc, 0x4a_97c9, 0x41_91c5, 0x39_89c1,
        0x31_81bd, 0x2a_7ab9, 0x22_72b5, 0x1c_6bb0, 0x17_64ab, 0x11_5ca5, 0x0b_559f, 0x08_4e97,
        0x08_468c, 0x08_3f81, 0x08_3776, 0x08_306b,
    ],
    // greens
    [
        0xf7_fcf5, 0xf2_faf0, 0xee_f8eb, 0xea_f7e6, 0xe6_f5e1, 0xe0_f3db, 0xd9_f0d4, 0xd3_edcc,
        0xcc_ebc5, 0xc4_e8bd, 0xbc_e4b5, 0xb3_e0ac, 0xaa_dda4, 0xa2_d99c, 0x98_d493, 0x8d_d08b,
        0x83_cb82, 0x79_c67a, 0x6e_c173, 0x62_bb6d, 0x56_b567, 0x4b_b062, 0x40_aa5c, 0x39_a256,
        0x32_9b51, 0x2b_944b, 0x24_8c46, 0x1d_8540, 0x15_7f3b, 0x0d_7835, 0x05_712f, 0x00_692a,
        0x00_6026, 0x00_5622, 0x00_4d1e, 0x00_441b,
    ],
    // greys
    [
        0xff_ffff, 0xfb_fbfb, 0xf8_f8f8, 0xf4_f4f4, 0xf1_f1f1, 0xec_ecec, 0xe7_e7e7, 0xe2_e2e2,
        0xdc_dcdc, 0xd7_d7d7, 0xd1_d1d1, 0xca_caca, 0xc4_c4c4, 0xbd_bdbd, 0xb5_b5b5, 0xac_acac,
        0xa3_a3a3, 0x9a_9a9a, 0x92_9292, 0x8a_8a8a, 0x82_8282, 0x7a_7a7a, 0x72_7272, 0x6a_6a6a,
        0x62_6262, 0x5b_5b5b, 0x53_5353, 0x4a_4a4a, 0x40_4040, 0x35_3535, 0x2b_2b2b, 0x21_2121,
        0x19_1919, 0x10_1010, 0x08_0808, 0x00_0000,
    ],
    // oranges
    [
        0xff_f5eb, 0xfe_f1e4, 0xfe_eedd, 0xfe_ead7, 0xfe_e7d0, 0xfd_e2c7, 0xfd_ddbd, 0xfd_d8b3,
        0xfd_d3a9, 0xfd_ce9e, 0xfd_c692, 0xfd_be85, 0xfd_b679, 0xfd_ae6c, 0xfd_a761, 0xfd_9f56,
        0xfd_984c, 0xfd_9041, 0xfb_8837, 0xf8_802d, 0xf6_7824, 0xf3_701b, 0xf0_6812, 0xea_600e,
        0xe5_580a, 0xdf_5106, 0xda_4902, 0xd0_4401, 0xc4_4001, 0xb8_3c02, 0xad_3802, 0xa2_3403,
        0x99_3103, 0x90_2d03, 0x87_2a03, 0x7f_2704,
    ],
    // reds
    [
        0xff_f5f0, 0xfe_f0e9, 0xfe_ebe2, 0xfe_e6db, 0xfe_e1d4, 0xfd_dacb, 0xfd_d2bf, 0xfc_c9b4,
        0xfc_c1a9, 0xfc_b89e, 0xfc_af93, 0xfc_a588, 0xfc_9c7e, 0xfc_9373, 0xfb_8a6a, 0xfb_8060,
        0xfb_7757, 0xfb_6e4e, 0xf9_6446, 0xf6_593f, 0xf4_4f38, 0xf1_4432, 0xed_3a2b, 0xe5_3228,
        0xdd_2a24, 0xd5_2121, 0xcd_191d, 0xc4_161b, 0xbb_1419, 0xb3_1217, 0xaa_1016, 0x9f_0d14,
        0x91_0a12, 0x83_0610, 0x75_030e, 0x67_000d,
    ],
    // spectral
    [
        0x9e_0142, 0xad_1245, 0xbd_2349, 0xcd_354d, 0xd9_444d, 0xe2_5249, 0xeb_5f46, 0xf4_6c43,
        0xf6_7f4b, 0xf9_9254, 0xfb_a45c, 0xfd_b566, 0xfd_c372, 0xfd_d17e, 0xfe_df8a, 0xfe_e899,
        0xfe_f1a8, 0xfe_fab7, 0xfb_fdb9, 0xf4_faae, 0xed_f7a3, 0xe6_f598, 0xd5_ee9b, 0xc4_e79e,
        0xb3_e0a2, 0xa1_d9a4, 0x8d_d1a4, 0x79_c9a4, 0x66_c2a5, 0x57_b1ab, 0x48_a0b2, 0x39_90b9,
        0x38_7fb9, 0x44_6fb1, 0x51_5fa9, 0x5e_4fa2,
    ],
    // polychrome (discrete)
    [
        0x5a_5156, 0xe4_e1e3, 0xf6_222e, 0xfe_00fa, 0x16_ff32, 0x32_83fe, 0xfe_af16, 0xb0_0068,
        0x1c_ffce, 0x90_ad1c, 0x2e_d9ff, 0xde_a0fd, 0xaa_0dfe, 0xf8_a19f, 0x32_5a9b, 0xc4_451c,
        0x1c_8356, 0x85_660d, 0xb1_0da1, 0xfb_e426, 0x1c_be4f, 0xfa_0087, 0xfc_1cbf, 0xf7_e1a0,
        0xc0_75a6, 0x78_2ab6, 0xaa_f400, 0xbd_cdff, 0x82_2e1c, 0xb5_efb5, 0x7e_d7d1, 0x1c_7f93,
        0xd8_5ff7, 0x68_3b79, 0x66_b0ff, 0x3b_00fb,
    ],
];

/// giac's `colormap_names`.
const COLORMAP_NAMES: [&str; 24] = [
    "magma",
    "inferno",
    "plasma",
    "viridis",
    "jet",
    "parula",
    "gnuplot",
    "cividis",
    "cubehelix",
    "cyclic1",
    "cyclic2",
    "cyclic3",
    "cyclic4",
    "phase",
    "isoluminant",
    "cubic",
    "coolwarm",
    "haline",
    "blues",
    "greens",
    "greys",
    "oranges",
    "reds",
    "spectral",
];

/// giac's `polychrome_names`.
const POLYCHROME_NAMES: [&str; 36] = [
    "dark purplish gray",
    "purplish white",
    "vivid red",
    "vivid purple",
    "vivid yellowish green",
    "strong purplish blue",
    "vivid orange yellow",
    "vivid purplish red",
    "brilliant green",
    "vivid yellow green",
    "vivid blue",
    "brilliant purple",
    "vivid violet",
    "strong pink",
    "strong blue",
    "strong reddish orange",
    "vivid green",
    "light olive brown",
    "vivid reddish purple",
    "vivid greenish yellow",
    "vivid yellowish green",
    "vivid red",
    "vivid purplish red",
    "pale yellow",
    "strong reddish purple",
    "vivid violet",
    "vivid yellow green",
    "very light blue",
    "strong reddish brown",
    "very light yellowish green",
    "very light bluish green",
    "deep greenish blue",
    "vivid purple",
    "deep purple",
    "brilliant blue",
    "vivid violet",
];

/// giac's `arc_en_ciel` (plot.cc:1104-1132).
fn arc_en_ciel(k: i64) -> [i64; 3] {
    let k = (k + 21).rem_euclid(126);
    match k {
        0..21 => [251, 0, 12 * k],
        21..42 => [251 - 12 * (k - 21), 0, 251],
        42..63 => [0, (k - 42) * 12, 251],
        63..84 => [0, 251, 251 - (k - 63) * 12],
        84..105 => [(k - 84) * 12, 251, 0],
        _ => [251, 251 - (k - 105) * 12, 0],
    }
}

/// giac's `rgb565to888` (misc.cc:9647-9651).
fn rgb565to888(c: i64) -> i64 {
    let c = c & 0xffff;
    let (r, g, b) = ((c >> 11) & 0x1f, (c >> 5) & 0x3f, c & 0x1f);
    (r << 19) | (g << 10) | (b << 3)
}

/// giac's `index2rgb` (misc.cc:10504-10528), FLTK's colormap below 256;
/// `None` where giac fails.
fn index2rgb(c: i64) -> Option<[i64; 3]> {
    match c {
        256..382 => Some(arc_en_ciel(c)),
        382..512 => None,
        512.. => {
            let v = rgb565to888(c);
            Some([(v >> 16) & 255, (v >> 8) & 255, v & 255])
        }
        _ => {
            let v = i64::from(*FLTK.get(usize::try_from(c).ok()?)?);
            Some([v >> 24, (v >> 16) & 255, (v >> 8) & 255])
        }
    }
}

/// `_rgb`'s 565 word of nonnegative `r`, `g`, `b`, each clamped to 255
/// (misc.cc:10683-10694).
fn word565([r, g, b]: [i64; 3]) -> i64 {
    let (r, g, b) = (r.min(255), g.min(255), b.min(255));
    let d = ((b >> 3) & 0x1f) | (((g >> 2) & 0x3f) << 5) | (((r >> 3) & 0x1f) << 11);
    if (1..512).contains(&d) {
        d + (1 << 11)
    } else {
        d
    }
}

/// What `rgb` answers.
enum Colour {
    Index(i64),
    Rgb([i64; 3]),
    Undef,
}

/// `[a, b, c]` as a list of integers.
fn ints(v: [i64; 3]) -> Expr {
    list(v.iter().map(|x| Expr::from(*x)).collect())
}

fn undef() -> Expr {
    Expr::from(Symbol::INDETERMINATE)
}

/// A double as giac's `gen` keeps it: 64-bit giac (`SMARTPTR64`, no
/// `DOUBLEVAL`, gen.h:32, :747) stores the type in the low 5 bits of the
/// double's pattern, so every double through a `gen` (a parsed decimal, a
/// `gen` operation's result) loses them, truncated toward zero (probed:
/// `255*0.7-178.5` is `-2^-40`, `round(255*0.7)` 178, p8.cas, p7.cas).
fn kept(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & !31)
}

/// giac's `_round` on a double: `floor(x + 0.5)` (`round(-2.5)` is -2).
fn round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// A machine integer (giac's `_INT_`).
fn machine_int(e: &Expr) -> Option<i64> {
    e.as_i64().filter(|n| i32::try_from(*n).is_ok())
}

/// A double (giac's `_DOUBLE_`): a finite real ball's midpoint.
fn machine(e: &Expr) -> Option<f64> {
    match e.view() {
        View::Ball(b) if b.is_finite() => Some(b.mid().to_f64()),
        _ => None,
    }
}

/// A vector argument: one list's elements, or the arguments themselves
/// (giac's sequence), `None` for one other argument.
fn vector(args: &[Expr]) -> Option<&[Expr]> {
    match args {
        [a] if is_list(a) => Some(a.args()),
        [_] => None,
        _ => Some(args),
    }
}

/// `strtol(s, 16)` on a pair of bytes.
fn strtol(s: &[u8]) -> i64 {
    let mut i = 0;
    while s.get(i).is_some_and(|c| matches!(c, b' ' | b'\t'..=b'\r')) {
        i += 1;
    }
    let negative = s.get(i) == Some(&b'-');
    if matches!(s.get(i), Some(b'-' | b'+')) {
        i += 1;
    }
    let mut v = 0;
    while let Some(d) = s.get(i).and_then(|c| char::from(*c).to_digit(16)) {
        v = v * 16 + i64::from(d);
        i += 1;
    }
    if negative { -v } else { v }
}

/// `rgb` of a hex string (misc.cc:10664-10676).
fn hex(s: &str) -> Result<Colour, &'static str> {
    let s = s.trim_matches(' ');
    if s.is_empty() {
        return Ok(Colour::Index(56));
    }
    let mut b = s.strip_prefix('#').unwrap_or(s).as_bytes().to_vec();
    b.resize(6, b'0');
    let v = [strtol(&b[0..2]), strtol(&b[2..4]), strtol(&b[4..6])];
    if v.iter().any(|x| *x < 0) {
        return Err(SIZE);
    }
    Ok(Colour::Index(word565(v)))
}

/// `rgb` of `r`, `g`, `b` and an optional format (misc.cc:10677-10699).
fn triple(ev: &Eval<'_>, v: &[Expr]) -> Result<Colour, &'static str> {
    let [a, b, c, rest @ ..] = v else {
        return Err(SIZE);
    };
    let abc = [a, b, c];
    let mut n = [0; 3];
    let doubles = abc.iter().any(|x| matches!(x.view(), View::Ball(_)));
    for (k, x) in abc.iter().enumerate() {
        n[k] = if doubles {
            let f = kept(kept(255.0 * kept(real(ev, x).ok_or(SIZE)?)) + 0.5).floor();
            let f = Some(f).filter(|f| (-2_147_483_648.0..2_147_483_648.0).contains(f));
            f.map(|f| f as i64).ok_or(SIZE)?
        } else {
            machine_int(x).ok_or(SIZE)?
        };
    }
    if n.iter().any(|x| *x < 0) {
        return Err(SIZE);
    }
    let d = match rest {
        [m] if m.as_i64() == Some(888) => {
            let d = (n[0].min(255) << 16) | (n[1].min(255) << 8) | n[2].min(255);
            if (1..512).contains(&d) {
                d + (1 << 16)
            } else {
                d
            }
        }
        [m] if m.as_i64() != Some(565) => return Err(SIZE),
        _ => word565(n),
    };
    Ok(Colour::Index(d))
}

/// giac's `_rgb` (misc.cc:10637-10699).
fn colour_of(ev: &Eval<'_>, args: &[Expr]) -> Result<Colour, &'static str> {
    let [a] = args else {
        return triple(ev, args);
    };
    if let Some(w) = options::colour(a) {
        return Ok(index2rgb(w).map_or(Colour::Undef, Colour::Rgb));
    }
    if let Some(n) = machine_int(a) {
        let col = n % 0xff_ffff;
        let col = if col < 0 { col + 0xff_ffff } else { col };
        return Ok(match col {
            ..383 => Colour::Index(col),
            383..512 => Colour::Undef,
            _ => Colour::Index(word565([(col >> 16) & 255, (col >> 8) & 255, col & 255])),
        });
    }
    if let Some(s) = a.as_str() {
        return hex(s);
    }
    if is_list(a) {
        return triple(ev, a.args());
    }
    Err(SIZE)
}

/// `Rgb[…]`: a colour index, or a colour word's `[r, g, b]`.
pub(in crate::native) fn rgb(ev: &mut Eval<'_>, e: &Expr) -> Native {
    match colour_of(ev, e.args()) {
        Ok(Colour::Index(n)) => Ok(Some(Expr::from(n))),
        Ok(Colour::Rgb(v)) => Ok(Some(ints(v))),
        Ok(Colour::Undef) => Ok(Some(undef())),
        Err(why) => refuse(ev, e, why),
    }
}

/// giac's `rgb2hsv` (misc.cc:10530-10546): `[h/360, s, v]`, each `gen`
/// operation's double through [`kept`].
fn to_hsv([r, g, b]: [f64; 3]) -> [f64; 3] {
    let v = r.max(g).max(b);
    if v == 0.0 {
        return [0.0; 3];
    }
    let x = r.min(g).min(b);
    let d = kept(v - x);
    let s = kept(d / v);
    if s == 0.0 {
        return [0.0, 0.0, v];
    }
    let (rr, gg, bb) = (
        kept(kept(v - r) / d),
        kept(kept(v - g) / d),
        kept(kept(v - b) / d),
    );
    #[allow(clippy::float_cmp, reason = "giac's is_zero on doubles is exact")]
    let h = if r == v {
        if g == x { 5.0 + bb } else { 1.0 - gg }
    } else if g == v {
        if b == x { 1.0 + rr } else { 3.0 - bb }
    } else if r == x {
        3.0 + gg
    } else {
        5.0 - rr
    };
    [kept(kept(h) / 6.0), s, v]
}

/// giac's `hsv2rgb` (misc.cc:10548-10564), each `gen` operation's double
/// through [`kept`].
fn to_rgb([h, s, v]: [f64; 3]) -> [f64; 3] {
    if s == 0.0 {
        return [v; 3];
    }
    let h = kept(6.0 * h.clamp(0.0, 1.0));
    let i = h.floor();
    let f = kept(h - i);
    let m = kept(v * kept(1.0 - s));
    let n = kept(v * kept(1.0 - kept(s * f)));
    let k = kept(v * kept(1.0 - kept(s * kept(1.0 - f))));
    match i as i64 {
        1 => [n, v, m],
        2 => [m, v, k],
        3 => [m, n, v],
        4 => [k, m, v],
        5 => [v, m, n],
        _ => [v, k, m],
    }
}

/// giac's `_round(scale*x)` each: the product a `gen` double, then
/// [`round`].
fn rounded(v: [f64; 3], scale: [f64; 3]) -> Expr {
    ints([0, 1, 2].map(|k| round(kept(scale[k] * v[k]))))
}

/// Integers scaled by `scale` (C doubles), or reals by `real` (giac's
/// `evalf_double`, through [`kept`]); `None` when neither.
fn scaled(
    ev: &Eval<'_>,
    v: &[Expr],
    scale: [f64; 3],
    integers: fn(&Expr) -> Option<i64>,
    reals: fn(&Eval<'_>, &Expr) -> Option<f64>,
) -> Option<[f64; 3]> {
    let all: Option<Vec<i64>> = v.iter().map(integers).collect();
    if let Some(n) = all {
        return Some([0, 1, 2].map(|k| n[k] as f64 / scale[k]));
    }
    let r: Option<Vec<f64>> = v.iter().map(|x| reals(ev, x).map(kept)).collect();
    let r = r?;
    Some([r[0], r[1], r[2]])
}

/// Whether each of `v` lies in [0, 1].
fn unit(v: [f64; 3]) -> bool {
    v.iter().all(|x| (0.0..=1.0).contains(x))
}

/// `Hsv[h, s, v]`: the colour index (misc.cc:10704-10735).
pub(in crate::native) fn hsv(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let args = e.args();
    if let [a] = args
        && let Some(w) = options::colour(a)
    {
        return Ok(Some(match index2rgb(w) {
            Some(c) => to_degrees(c.map(|x| kept(x as f64 / 255.0))),
            None => undef(),
        }));
    }
    let Some(v) = vector(args) else {
        return refuse(ev, e, TYPE);
    };
    if v.len() != 3 {
        return refuse(ev, e, DIMENSION);
    }
    let all: Option<Vec<i64>> = v.iter().map(Expr::as_i64).collect();
    let hsv = if let Some(n) = all {
        [
            (n[0] % 360) as f64 / 360.0,
            n[1].clamp(0, 100) as f64 / 100.0,
            n[2].clamp(0, 100) as f64 / 100.0,
        ]
        .map(kept)
    } else {
        let r: Option<Vec<f64>> = v.iter().map(|x| real(ev, x).map(kept)).collect();
        let Some(r) = r else {
            return refuse(ev, e, TYPE);
        };
        let r = [r[0], r[1], r[2]];
        if !unit(r) {
            return refuse(ev, e, SIZE);
        }
        r
    };
    // `_rgb` of the doubles: `floor(255*x + .5)` in `gen` operations.
    let n = to_rgb(hsv).map(|x| kept(kept(255.0 * x) + 0.5).floor() as i64);
    Ok(Some(Expr::from(word565(n))))
}

/// `rgb2hsv`'s answer from `[r, g, b]` in [0, 1].
fn to_degrees(rgb: [f64; 3]) -> Expr {
    rounded(to_hsv(rgb), [360.0, 100.0, 100.0])
}

/// `Rgb2Hsv[{r, g, b}]` (misc.cc:10566-10601).
pub(in crate::native) fn rgb2hsv(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let args = e.args();
    let rgb = match vector(args).filter(|v| v.len() == 3) {
        Some(v) => {
            let Some(rgb) = scaled(ev, v, [255.0; 3], Expr::as_i64, real) else {
                return refuse(ev, e, SIZE);
            };
            if !unit(rgb) {
                return refuse(ev, e, SIZE);
            }
            rgb.map(kept)
        }
        None => match colour_of(ev, args) {
            Ok(Colour::Index(c)) => index2rgb(c)
                .unwrap_or([0; 3])
                .map(|x| kept(x as f64 / 255.0)),
            Ok(_) => return Ok(Some(undef())),
            Err(why) => return refuse(ev, e, why),
        },
    };
    Ok(Some(to_degrees(rgb)))
}

/// `Hsv2Rgb[{h, s, v}]` (misc.cc:10603-10635).
pub(in crate::native) fn hsv2rgb(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let Some(v) = vector(e.args()) else {
        return refuse(ev, e, TYPE);
    };
    if v.len() != 3 {
        return refuse(ev, e, DIMENSION);
    }
    let Some(hsv) = scaled(ev, v, [360.0, 100.0, 100.0], Expr::as_i64, real) else {
        return refuse(ev, e, TYPE);
    };
    if !unit(hsv) {
        return refuse(ev, e, SIZE);
    }
    Ok(Some(rounded(to_rgb(hsv.map(kept)), [255.0; 3])))
}

/// sRGB companding and its inverse (plot.cc:17441-17446).
fn expand(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn compress(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// giac's `rgb2xyz` (plot.cc:17447-17455), D65.
fn to_xyz(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(|v| expand(v.max(0.0)).min(1.0));
    [
        0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b,
        0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b,
        0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b,
    ]
}

/// giac's `xyz2rgb` (plot.cc:17456-17463), D65.
fn from_xyz([x, y, z]: [f64; 3]) -> [f64; 3] {
    let r = 3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z;
    let g = -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z;
    let b = 0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z;
    [r, g, b].map(|v| compress(v.max(0.0)).min(1.0))
}

/// `Rgb2Xyz[{r, g, b}]` (plot.cc:17473-17502): white E, as doubles.
pub(in crate::native) fn rgb2xyz(ev: &mut Eval<'_>, e: &Expr) -> Native {
    const INVALID: &str = "Invalid argument";
    let args = e.args();
    let rgb = if let [a] = args
        && let Some(w) = options::colour(a)
    {
        let Some(c) = index2rgb(w) else {
            return refuse(ev, e, INVALID);
        };
        c.map(|x| x as f64 / 255.0)
    } else {
        let Some(v) = vector(args) else {
            return refuse(ev, e, INVALID);
        };
        if v.len() != 3 {
            return refuse(ev, e, DIMENSION);
        }
        let Some(rgb) = scaled(ev, v, [255.0; 3], Expr::as_i64, |_, x| machine(x)) else {
            return refuse(ev, e, NUMBERS);
        };
        if !unit(rgb) {
            return refuse(ev, e, "Invalid RGB value(s)");
        }
        rgb
    };
    let [x, y, z] = to_xyz(rgb);
    let xyz = [
        x * 1.050_261_6 + y * 0.027_075_7 - z * 0.023_252_3,
        x * 0.039_065 + y * 0.972_950_2 - z * 0.009_257_9,
        -x * 0.002_404_7 + y * 0.002_644_6 + z * 0.918_087_3,
    ];
    Ok(Some(list(
        xyz.iter()
            .map(|v| double(kept(v.clamp(0.0, 1.0))))
            .collect(),
    )))
}

/// `Xyz2Rgb[{x, y, z}]` (plot.cc:17508-17529).
pub(in crate::native) fn xyz2rgb(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let Some(v) = vector(e.args()) else {
        return refuse(ev, e, TYPE);
    };
    if v.len() != 3 {
        return refuse(ev, e, DIMENSION);
    }
    let r: Option<Vec<f64>> = v.iter().map(|x| machine(x).map(kept)).collect();
    let Some(r) = r else {
        return refuse(ev, e, NUMBERS);
    };
    let [x, y, z] = [r[0], r[1], r[2]];
    if !unit([x, y, z]) {
        return refuse(ev, e, "Invalid XYZ value(s)");
    }
    let rgb = from_xyz([
        x * 0.953_187_4 - y * 0.026_590_6 + z * 0.023_873_1,
        -x * 0.038_246_7 + y * 1.028_840_6 + z * 0.009_406,
        x * 0.002_606_8 - y * 0.003_033_2 + z * 1.089_256_5,
    ]);
    Ok(Some(rounded(rgb.map(kept), [255.0; 3])))
}

/// giac's `blend` in doubles (plot.cc:17532-17538).
fn blend(c1: [f64; 3], c2: [f64; 3], t: f64) -> [f64; 3] {
    let (x1, x2) = (to_xyz(c1), to_xyz(c2));
    let t = t.clamp(0.0, 1.0);
    from_xyz([0, 1, 2].map(|k| (1.0 - t) * x1[k] + t * x2[k]))
}

/// Palette `p`'s entry `col`, channel `chn` over 255 (`hex2chn`).
fn channel(p: i64, col: i64, chn: i64) -> i64 {
    let palette = usize::try_from(p - COLORMAP_OFFSET).ok();
    let entry = palette
        .and_then(|p| BUILTIN_COLORMAPS.get(p))
        .zip(usize::try_from(col).ok())
        .and_then(|(m, col)| m.get(col));
    entry.map_or(0, |v| (i64::from(*v) >> (16 - chn * 8)) & 255)
}

/// giac's `in_colormap_color_rgb` (plot.cc:17552-17562).
fn in_colormap(p: i64, t: f64) -> [i64; 3] {
    let n = COLORMAP_SIZE - 1;
    let n1 = ((t * n as f64).floor() as i64).max(0);
    let n2 = ((t * n as f64).ceil() as i64).min(n);
    let c1 = [0, 1, 2].map(|k| channel(p, n1, k) as f64 / 255.0);
    let c2 = [0, 1, 2].map(|k| channel(p, n2, k) as f64 / 255.0);
    let u = t * n as f64 - n1 as f64;
    blend(c1, c2, u).map(|x| (x * 255.0 + 0.5).floor() as i64)
}

/// giac's `colormap_color` (plot.cc:17568-17601): the colour index at `t`
/// of palette `pal`.
fn colormap_color(pal: i64, t: f64) -> i64 {
    let cmap = pal >> 2;
    // giac's `min(1, max(0, t))`: 0 for NaN (`n = 1` colours).
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let t = if pal & 1 == 0 { t } else { 1.0 - t };
    if cmap == 1 {
        // FLTK's grey ramp
        return (32.0 * t + 55.0 * (1.0 - t) + 0.5).floor() as i64;
    }
    if cmap == 0 || cmap == 7 {
        let width = if cmap == 0 { 125.0 } else { 105.0 };
        return 256 + (width * t) as i64;
    }
    let rgb = in_colormap(cmap, t);
    let rgb = if pal & 2 == 0 {
        rgb
    } else {
        rgb.map(|x| 255 - x)
    };
    word565(rgb)
}

/// giac's `discrete_colormap_color` (plot.cc:17607-17618).
fn discrete(i: i64) -> i64 {
    let i = i.rem_euclid(COLORMAP_SIZE);
    word565([0, 1, 2].map(|k| channel(COLORMAP_COUNT + COLORMAP_OFFSET, i, k)))
}

/// giac's `name2cmap_index` (plot.cc:17619-17627).
fn name_index(name: &str) -> Option<i64> {
    match name {
        "default" => Some(0),
        "rainbow" => Some(7 << 2),
        _ => {
            let i = COLORMAP_NAMES.iter().position(|n| *n == name)?;
            Some((i64::try_from(i).ok()? + COLORMAP_OFFSET) << 2)
        }
    }
}

/// giac's `pal2name` (plot.cc:17628-17647).
fn pal_name(pal: i64) -> String {
    let k = pal >> 2;
    let mut name = match k {
        0 => "default".to_owned(),
        7 => "rainbow".to_owned(),
        _ => usize::try_from(k - COLORMAP_OFFSET)
            .ok()
            .and_then(|k| COLORMAP_NAMES.get(k))
            .map_or_else(String::new, |n| (*n).to_owned()),
    };
    if pal & 3 != 0 {
        name.push_str(" (");
        if pal & 2 != 0 {
            name.push('I');
        }
        if pal & 1 != 0 {
            name.push('R');
        }
        name.push(')');
    }
    name
}

/// An integer as giac's `is_integer`: a plain one or a colour word.
fn integer(e: &Expr) -> Option<i64> {
    options::colour(e).or_else(|| e.as_i64())
}

/// giac's `int2colormap` (plot.cc:17648-17659): a colour word names a
/// palette (`red` `reds`, …), a plain integer is one.
fn palette_number(e: &Expr) -> Option<i64> {
    if let Some(w) = options::colour(e) {
        return Some(match w {
            1 => 22,
            2 => 19,
            4 => 18,
            92 => 21,
            47 => 20,
            _ => -1,
        });
    }
    e.as_i64()
}

fn is_discrete(s: &str) -> bool {
    s == "discrete" || s == "polychrome"
}

/// What a colormap's first argument names.
enum Map {
    Palette(i64),
    Discrete,
}

/// The first argument of `colormap(map, …)` (plot.cc:17705-17717).
fn map_of(cmap: &Expr) -> Result<Map, &'static str> {
    if let Some(p) = palette_number(cmap) {
        if !(0..COLORMAP_COUNT).contains(&p) {
            return Err("Invalid colormap index");
        }
        return Ok(Map::Palette((p + COLORMAP_OFFSET) << 2));
    }
    match cmap.as_str() {
        Some(s) if is_discrete(s) => Ok(Map::Discrete),
        Some(s) => name_index(s).map(Map::Palette).ok_or(UNKNOWN),
        None => Err("First argument should be a colormap index or name"),
    }
}

/// The polychrome colours `cs` names (plot.cc:17721-17739).
fn polychrome(cs: &str) -> Expr {
    if let Some(i) = POLYCHROME_NAMES.iter().position(|n| *n == cs) {
        return Expr::from(discrete(i64::try_from(i).unwrap_or(0)));
    }
    let mut found = Vec::new();
    for (i, pn) in (0_i64..).zip(POLYCHROME_NAMES) {
        let Some(at) = pn.find(cs) else {
            continue;
        };
        let (bytes, end) = (pn.as_bytes(), at + cs.len());
        let starts = at == 0 || bytes[at - 1] == b' ';
        let ends = end == pn.len() || bytes[end] == b' ';
        if starts && ends {
            found.push(Expr::from(discrete(i)));
        }
    }
    list(found)
}

/// The colormaps `pals` drawn, stacked 15 apart (plot.cc:17761-17775).
fn drawing(e: &Expr, pals: &[i64]) -> Expr {
    const N: i64 = 200;
    let pt = |x: i64, y: i64| z(x as f64, y as f64).unwrap_or_else(undef);
    let mut items = Vec::new();
    let mut y = 0;
    for &pal in pals {
        for i in 0..N {
            let c = colormap_color(pal, i as f64 / N as f64);
            let (a, b) = (pt(i, y), pt(i + 1, y));
            let (c2, d) = (pt(i + 1, 12 + y), pt(i, 12 + y));
            // giac repeats `a` to close; ours is closed implicitly.
            let corners = vec![a, b, c2, d];
            items.push(item(
                Symbol::GRAPHIC_POLYGON,
                FILL + c,
                "",
                vec![list(corners)],
            ));
        }
        items.push(item(
            Symbol::GRAPHIC_TEXT,
            NAME,
            &pal_name(pal),
            vec![pt(0, 12 + y)],
        ));
        y -= 15;
    }
    let (x, y) = (widen(0.0, N as f64), widen((y + 15) as f64, 12.0));
    let own = [
        (Symbol::AXES, Expr::from(0)),
        (Symbol::GL_ORTHO, Expr::from(1)),
    ];
    let view = Options::default().view(ends(None, x), ends(None, y), &own);
    Expr::call(Symbol::GRAPHIC, [e.clone(), view, list(items)])
}

/// giac's `_colormap` (plot.cc:17662-17792).
fn colormap_of(ev: &Eval<'_>, e: &Expr) -> Result<Expr, &'static str> {
    let args = e.args();
    if let [g] = args {
        if let Some(p) = palette_number(g) {
            if !(0..COLORMAP_COUNT).contains(&p) {
                return Err("Invalid colormap specification");
            }
            return Ok(Expr::from((p + COLORMAP_OFFSET) << 2));
        }
        return match g.as_str() {
            Some(s) if is_discrete(s) => Ok(list(
                (0..COLORMAP_SIZE)
                    .map(|i| Expr::from(discrete(i)))
                    .collect(),
            )),
            Some(s) => name_index(s).map(Expr::from).ok_or(UNKNOWN),
            None => Err(SIZE),
        };
    }
    let (Some(cmap), Some(last), 2..=4) = (args.first(), args.last(), args.len()) else {
        return Err(DIMENSION);
    };
    let display = is(last, Symbol::DISPLAY, "display");
    if is_list(cmap) {
        if args.len() > 2 {
            return Err("Expected 2 arguments");
        }
        if !display {
            return Err("Multiple colormaps can be displayed only");
        }
        if cmap.args().is_empty() {
            return Ok(list(Vec::new()));
        }
        let mut pals = Vec::new();
        for m in cmap.args() {
            match map_of(m) {
                Ok(Map::Palette(p)) => pals.push(p),
                Ok(Map::Discrete) => return Err(INDICES),
                Err(_) if is_list(m) => return Err(SIZE),
                Err(why) => return Err(why),
            }
        }
        return Ok(drawing(e, &pals));
    }
    let mut pal = match map_of(cmap)? {
        Map::Palette(p) => p,
        Map::Discrete => {
            if let Some(cs) = last.as_str() {
                if args.len() != 2 {
                    return Err(DIMENSION);
                }
                return Ok(polychrome(cs));
            }
            let ind = match args {
                [_, l] if is_list(l) => l.args(),
                _ => &args[1..],
            };
            let found: Option<Vec<Expr>> = ind
                .iter()
                .map(|x| integer(x).map(|i| Expr::from(discrete(i))))
                .collect();
            return found.map(list).ok_or(INDICES);
        }
    };
    let last_is_t = display
        || integer(last).is_some()
        || real(ev, last).is_some_and(|t| (0.0..=1.0).contains(&t));
    let modifiers = if last_is_t {
        &args[1..args.len() - 1]
    } else {
        &args[1..]
    };
    for m in modifiers.iter().rev() {
        if is(m, Symbol::INVERSE, "inv") {
            pal |= 2;
        } else if is(m, Symbol::REVERSE, "reverse") {
            pal |= 1;
        } else {
            return Err("Expected a palette modifier");
        }
    }
    if !last_is_t {
        return Ok(Expr::from(pal));
    }
    if display {
        return Ok(drawing(e, &[pal]));
    }
    if let Some(n) = integer(last) {
        if n < 0 {
            return Err(DIMENSION);
        }
        if n > MAX_COLOURS {
            return Err("colormap: too many colours (at most 40000)");
        }
        let colours = (0..n).map(|i| Expr::from(colormap_color(pal, i as f64 / (n - 1) as f64)));
        return Ok(list(colours.collect()));
    }
    let t = real(ev, last).ok_or(SIZE)?;
    Ok(Expr::from(colormap_color(pal, t)))
}

/// `Colormap[…]`: a palette index, its colours, or its drawing.
pub(in crate::native) fn colormap(ev: &mut Eval<'_>, e: &Expr) -> Native {
    match colormap_of(ev, e) {
        Ok(r) => Ok(Some(r)),
        Err(why) => refuse(ev, e, why),
    }
}

/// A line's dashes, `(w >> 22) & 7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Solid,
    Dash,
    Dot,
    DashDot,
    DashDotDot,
}

/// A line's cap, `(w >> 22) & 7` from 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Flat,
    Round,
    Square,
}

/// A point's mark, `(w >> 25) & 7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Cross,
    Rhombus,
    Plus,
    Square,
    Invisible,
    Triangle,
    Star,
    Point,
}

impl Line {
    /// The JSON word (CAS-DOC-63 §6).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Line::Solid => "solid",
            Line::Dash => "dash",
            Line::Dot => "dot",
            Line::DashDot => "dashdot",
            Line::DashDotDot => "dashdotdot",
        }
    }
}

impl Cap {
    /// The JSON word (CAS-DOC-63 §6).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Cap::Flat => "flat",
            Cap::Round => "round",
            Cap::Square => "square",
        }
    }
}

impl Mark {
    /// The JSON word (CAS-DOC-63 §6).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Mark::Cross => "cross",
            Mark::Rhombus => "rhombus",
            Mark::Plus => "plus",
            Mark::Square => "square",
            Mark::Invisible => "invisible",
            Mark::Triangle => "triangle",
            Mark::Star => "star",
            Mark::Point => "point",
        }
    }
}

/// An attribute word decoded (dispatch.h:500-573, CAS-DOC-63 §6).
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// `"#rrggbb"` of the colour index in the low 16 bits.
    pub color: String,
    pub line_width: i64,
    pub point_width: i64,
    pub line: Line,
    pub cap: Option<Cap>,
    pub point: Mark,
    pub fill: bool,
    /// 1 unless filled, then `(7 - p)/7`, `p = (w >> 19) & 7`.
    pub opacity: f64,
    /// 1 .. 4.
    pub quadrant: i64,
    pub hidden: bool,
}

/// The attribute word `word` decoded: colour from its low 16 bits
/// ([`index2rgb`], unassigned black), widths `((w >> 16) & 7) + 1` and
/// `((w >> 19) & 7) + 1`, line `(w >> 22) & 7` (5, 6, 7 solid with a flat,
/// round, square cap), point `(w >> 25) & 7`, fill bit 30, quadrant
/// `((w >> 28) & 3) + 1`, hidden name bit 31.
#[must_use]
pub fn style(word: i64) -> Style {
    let bits = |shift: u32| (word >> shift) & 7;
    let [r, g, b] = index2rgb(word & 0xffff).unwrap_or([0; 3]);
    let (line, cap) = match bits(22) {
        1 => (Line::Dash, None),
        2 => (Line::Dot, None),
        3 => (Line::DashDot, None),
        4 => (Line::DashDotDot, None),
        5 => (Line::Solid, Some(Cap::Flat)),
        6 => (Line::Solid, Some(Cap::Round)),
        7 => (Line::Solid, Some(Cap::Square)),
        _ => (Line::Solid, None),
    };
    let point = match bits(25) {
        1 => Mark::Rhombus,
        2 => Mark::Plus,
        3 => Mark::Square,
        4 => Mark::Invisible,
        5 => Mark::Triangle,
        6 => Mark::Star,
        7 => Mark::Point,
        _ => Mark::Cross,
    };
    let fill = word & (1 << 30) != 0;
    let opacity = if fill {
        (7 - bits(19)) as f64 / 7.0
    } else {
        1.0
    };
    Style {
        color: format!("#{r:02x}{g:02x}{b:02x}"),
        line_width: bits(16) + 1,
        point_width: bits(19) + 1,
        line,
        cap,
        point,
        fill,
        opacity,
        quadrant: ((word >> 28) & 3) + 1,
        hidden: word & (1 << 31) != 0,
    }
}
