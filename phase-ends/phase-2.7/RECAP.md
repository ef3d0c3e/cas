## Recap
Phase 2.7, Plotting II: statistics plots and 3D, closed on the developer's yes. Final gate on fa4a2548: CI 47126629159 green (8 jobs) and Fuzz 47126629158 green (59 jobs). CAS-734 to CAS-743 are done. Design page CAS-DOC-63 (draft) gained §13-§16, and 32 of its 35 entries are built.

Built:
- T2-T4, the statistics plots: histogram, bar_plot and pie, with the exact `GraphicArc` head for pie slices. histogram ports giac's f64 binning loop instead of reusing `classes` (R262). boxwhisker draws our quartiles (departure class 7). Also scatterplot, polygonplot, polygonscatterplot, batons, plotcdf/cdfplot and the six regression plots; their legends are empty unless `legend=` is given, because giac 2.0.0.21 rejects `equation` and `correlation`.
- T5: `GraphicSurface` for plot3d and plotfunc of two variables (surface.rs), on giac's f64 grids (27x27 by default, step 0.1 for plot3d's parametric form). Holes come from the sample, edge and interior enclosure rules, with 32768 enclosures per call. `z=a..b` is read by position; only `gl_z` is an option key.
- T6: `GraphicCurve3D` through plotparam and plot3d's one-parameter form, parametric surfaces, frame_3d and Ox/Oy/Oz_3d_unit_vector.
- T7: 3D view options (gl_ztick, the z axis unit, colour and name, gl_quaternion, gl_texture in the view), and `axis` with six or more bounds is 3D.
- T8: the cas/run JSON kinds surface, curve3d, segment3d, vector3d and arc, the view's z fields, and cas/plot `window.z` (3D graphics only). These are additive under contract version 1, so app/ is unchanged, and a Neovim check 10 was added.

Fuzz fixes:
- CAS-741: a terms budget for the orthogonal-polynomial recurrence.
- CAS-742: plotproba refuses a matrix with empty rows.
- CAS-743: the sampler's numeric fallback is capped at 256 bits.

Out of gen 2 (R261): erase3d, gnuplot and gl_rotation. Probe inputs are in crates/cas-core/proto/plot/. Cookbook C0177-C0187.

Open:
- lang_session INITED is about 667 s (was 435 s) and does no fuzzing after start-up. The cause is ball power chains, not plotting, and the evidence is on CAS-719. Claude recommended planning CAS-719 into 2.9 instead of the backlog.
- CAS-DOC-57 to 63 are drafts.
- The frozen plan's Context still cites .run/2.7/probes/.
- The developer's files are untouched.
