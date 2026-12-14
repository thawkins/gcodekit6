# feveal/gcodekit5-design last-50-commits sync check (2026-12-14)

Range checked: `b7f95b6` (2026-11-01) .. `ba6d59c` (2026-12-13), 50 commits (no merges).
Fork source read from a shallow clone in `target/temp/gk5d`.

## Already in gcodekit6 (no work)

| Fork change | gcodekit6 |
|---|---|
| ef2ea1d, 1af91dc, 88c7171, ba6d59c object visibility; hidden objects give no G-code | Layers eye toggle; `is_exported` skips hidden shapes. Difference: gcodekit6 does not save visibility in the design (deliberate, `panes/designer/layers.rs`) |
| 1af91dc Timing Pulley shape | `Shape::TimingPulley`, properties pane |
| 4ed235b single Arc Segment Length setting; invalid arc radii fall back to G1 | `arc_segment_length`; `gcode_gen.rs` radius check (0.005 mm) |
| 547f9e2 arc-centre-outside-work-area warning removed; tool offset mode reaches selection | Only toolpath extents are checked; offset mode is a shape property |
| 342dad6 G-code generation picks 2D view for Laser 2D, 3D for CNC | `app/designer_files.rs` seeds `view_2d` from machine mode |
| 8531fa5 drag threshold for moves and handles | egui `drag_started` already applies a threshold |
| f2cf67e boolean, mirror, align commands | Present as commands and context menu (placement differs: see gap 9) |
| 9943695, 53b53b8, 05fb251 Repetier Device Config, Retrieve when not connected | `firmware_settings` (GRBL + Repetier definitions), connection check before Retrieve |
| 3148852 simplified CAM Tools panel; icon, help, README, fmt/clippy, Cargo.lock, packaging commits | GTK layout or project housekeeping: not applicable |

## Missing in gcodekit6

| # | Fork change | Gap in gcodekit6 | Priority |
|---|---|---|---|
| 1 | 7c0ac4f Convert Text to Path | `DesignText::render()` is a bounding rectangle, so Convert to Path gives a rectangle, not glyph outlines | 1 |
| 2 | 7c0ac4f offset applied after fillet/chamfer; "Keep original" | `get_effective_shape` offsets first, then rounds; no `keep_original` field | 2 |
| 3 | 3b8dea4 offset of open polylines | Offsetting an open path is a no-op (`test_offset_open_path.rs`); fork makes a parallel polyline | 2 |
| 4 | c91a523 click selects the smallest object under the pointer | `select_at` picks the topmost; nested shapes cannot be clicked | 2 |
| 5 | 8531fa5 Divide path at a vertex; Join two paths at matching endpoints (0.1 mm) | Not present | 2 |
| 6 | c91a523 Shade object (laser area fill of a closed path: feed, travel, power, PPI, scan direction; even-odd spans) | Not present | 2 |
| 7 | 4e73d4f raster image mask (image + closed shape grouped; clips preview and engraving; saved) | Not present | 2 |
| 8 | 1af91dc gears/sprockets/pulleys from standard tables (gear modules, pressure angles, ISO chain pitches, belt profiles) | Free numeric fields only | 3 |
| 9 | f2cf67e canvas icon bar for boolean, mirror and align (removed from context menu) | Commands live in menus/context menu | 3 |
| 10 | 342dad6 visualizer wheel zooms toward the pointer; middle-drag pan; Shift/Ctrl+wheel scroll; Alt+wheel fast zoom | Visualizer zooms toward the orbit target | 3 |
| 12 | 1.0.1 Designer left panel uses icons instead of text labels (more compact) | Toolbox has text labels | 3 |
| 13 | 1.0.1 "Mirror on X/Y" renamed "Mirror Horizontal/Vertical" | Old names in context menu | 3 |
| 14 | 1.0.0 Convert to Path / Rectangle disabled when the selection is already all that type | Always enabled | 3 |
| 15 | 1.0.1 operations bar enable rules: boolean with 2+, mirror with 1+, align with 2+ selected; mask button with one image + one closed shape | Part of gap 9 | 3 |
| 11 | ad4383e "Show Edges Only" stock-removal view | Stock removal is shaded mesh only | 3 |

## Plan

Each step: TDD in the crate's `tests/`, `cargo fmt`, clippy with `-D warnings -W clippy::unwrap_used`,
nextest for the touched crate, CHANGELOG and SPEC entry. One PR per step.

1. **[Done 2026-12-14] Text to path (gap 1).** Add `DesignText::outline_path()` from `build_outline` (the
   `font_manager::OutlineBuilder` already exists), use it in `to_path_shape` for text. Verify: test that
   "A" converts to a path with more than 4 vertices and a hole. About 2 h.
2. **[Done 2026-12-14] Offset order + Keep original (gap 2).** Reorder `get_effective_shape` (fillet, chamfer, then offset);
   add `keep_original: bool` (serde default false) and `original_copy()`; draw and export the copy; add a
   checkbox to the Offset properties; one undo step. Verify: tests for corner radius kept after offset,
   copy exported only when offset != 0, old designs load. About 4 h.
3. **[Done 2026-12-14] Open polyline offset (gap 3).** Approved by the owner. `offset_open_points`
   ported (bisector joins, bevelled past a 4x miter); `test_offset_open_path.rs` now pins the parallel
   polyline. Lines still have no offset.
4. **[Done 2026-12-14] Smallest-first selection (gap 4).** In `SelectionManager::select_at`, keep the hit with the smallest
   bounding-box area (ties keep topmost), groups selected whole. Verify: nested-rectangle test. About 1 h.
5. **[Done 2026-12-14] Divide and Join paths (gap 5).** Designer functions `split_path_at(id, point, tol)` and
   `join_paths(a, b)` (0.1 mm endpoint match, refuse ambiguous/mismatched); context-menu entries; undo.
   Verify: port the cases of the fork's `test_path_split.rs`. About 6 h.
6. **[Done 2026-12-14] Shade object (gap 6).** New `Shape::Shade` (boundary path + feed, travel, power, PPI, direction),
   serialized as `shade`; `shade_engraver` for Laser 2D (spacing 25.4/PPI, even-odd spans, G0 to span,
   G1 with S); canvas fill; properties; context-menu "Shade" on one closed path. Verify: port
   `test_shade_object.rs` cases. About 1.5 days.
7. **[Done 2026-12-14] Raster mask (gap 7).** Mask relation on a group (one image + one closed straight-edged shape);
   image engraver clips scan spans to the mask; canvas clip; save/load. Verify: port
   `test_mask_engraving.rs` cases. About 2 days.
8. **[Done 2026-12-14] Visualizer pointer zoom and wheel scheme (gap 10).** `Camera::zoom_at(pointer)`, middle-drag pan,
   modifiers as the Designer. Verify: camera unit test that the point under the pointer stays fixed.
   About 3 h.
9. **[Done 2026-12-14] Operations bar (gaps 9, 13, 15).** Its row sits under the view
   toolbar's row, since both fit side by side only on canvases over about 1110 points wide. Icon bar at the top left of the Designer canvas: Union,
   Difference, Intersection, Mirror Horizontal/Vertical, six Align actions, and the mask button
   (after step 7); enable rules as gap 15; remove those entries from the context menu; rename the
   mirror strings in every catalog. Verify: UI test of enable rules per selection count. About 1 day.
10. **[Done 2026-12-14] Compact icon toolbox (gap 12)** and **Convert enable rules (gap 14).** Icons with tooltips
    for the left panel; disable Convert to Path/Rectangle when already that type. Verify: UI test
    of the enable rule; screenshot check. About 0.5 day.
11. **[Done 2026-12-14] Standards presets (gap 8)** and **edges-only stock view (gap 11)**: confirmed
    by the owner. The fork's "Standard" check with scaling and its Library rename were not ported.

Source for items 12-15: the gcodekit5-design author's 1.0.0/1.0.1 changelog, added on owner request
2026-12-14. Its "boolean results are closed so offset keeps holes" fix is already covered in
gcodekit6 (`test_chamfer_dimensions.rs` `test_offset_keeps_holes_and_moves_them`).

Do now: steps 1, 2, 4 (clear bugs or small, no decision needed).
Needs owner decision first: steps 3 and 11.
