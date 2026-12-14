# Change report: 2026-12-11 to 2026-12-14

All 14 commits in this window landed on 2026-12-14. Nothing was committed from 2026-12-11 to
2026-12-13. The work came in through two merged PRs: thawkins/gcodekit6#125 and
thawkins/gcodekit6#126.

## Where the changes came from

| Source | How the need was found |
|---|---|
| A. The gcodekit5-design fork (feveal/gcodekit5-design) | A sync check of the fork's last 50 commits (`b7f95b6`..`ba6d59c`) and its 1.0.0/1.0.1 changelog, compared feature by feature against gcodekit6. Result: `docs/reports/2026-12-14-gcodekit5-design-sync-plan.md`, 15 numbered gaps and an 11-step plan. |
| B. The upstream gcodekit5 repo | The same check on gcodekit5's last 50 commits (`81a97b2`..`61243d0`). One gap found (window-size memory); the owner kept D-10, so nothing was ported. Recorded in `docs/reports/2026-12-14-gcodekit5-sync-plan.md`. |
| C. Automated PR review | Copilot Code Review inline comments: 8 on PR 125, 4 on PR 126. Each was fixed in a follow-up commit. |
| D. CI dependency audit | The "Dependency Audit" job (`cargo deny`) failed on commit `1603ad60` with three serde_json advisories. |

Owner decisions also gated plan step 3 (open-polyline offset) and step 11 (standards presets and
edges-only view).

## PR 125: port gcodekit5-design features (opened 02:25 UTC, merged 03:05 UTC)

Plan steps 1, 2 and 4-11, one commit per step. All from source A.

1. `353c9fd7`: text to path, Keep original, nested pick, Divide/Join (gaps 1, 2, 4, 5; fork
   `7c0ac4f`, `c91a523`, `8531fa5`).
   - Convert to Path on text gives the glyph outlines instead of the bounding rectangle
     (`DesignText::outline_path`).
   - Fillet and chamfer are applied before the offset, so they add up.
   - "Keep original" draws, cuts, previews and exports the un-offset shape too; saved as
     `keep_original`.
   - A click picks the smallest shape under the pointer; `picking::topmost_shape_at` renamed
     `shape_at`.
   - Divide (at the right-clicked vertex) and Join (open ends within 0.1 mm), one undo step each.
   - Added both sync reports and translations in de, es, fr, it and pt.
   - Found by code inspection during the sync (`DesignText::render()` returned a rectangle,
     `select_at` picked the topmost shape).
2. `18bdefcf`: Shade object (gap 6, fork `c91a523`). Laser area fill of a closed path with its own
   feed, travel, power, PPI and scan direction, even-odd holes; saved as `shade`; own Properties
   section; skipped in CNC modes.
3. `6d53031f`: raster image masks (gap 7, fork `4e73d4f`). An image grouped with one closed boundary
   is engraved only inside it (camtools `BitmapImageEngraver::with_clip`); saved as `mask_group`.
   Also fixed an unplanned bug found during the work: loaded group ids were reused by new groups.
4. `6f72ab3f`: one wheel scheme for Designer and Visualizer (gap 10, fork `342dad6`). New
   `panes::wheel` module: zoom toward the pointer, Shift/Ctrl+wheel scroll, Alt+wheel fast zoom,
   middle-drag pan, pinch zoom; camera `zoom_scroll_at`.
5. `e8734241`: canvas operations bar (gaps 9, 13, 15; fork `f2cf67e` and the 1.0.1 changelog).
   Union, Diff, Inter, Mirror, six Align actions and Image Mask, each enabled only for a suitable
   selection; removed from the context menu; "Mirror on X/Y" renamed "Mirror Horizontal/Vertical".
6. `7f748536`: icon toolbox and Convert rules (gaps 12, 14; 1.0.0/1.0.1 changelog). Four icon buttons
   replace the mode radios and section headers; Convert to Path/Rectangle disabled when the whole
   selection is already that type.
7. `a1f0daa9`: standards presets and stock edges view (gaps 8, 11; fork `1af91dc`, `ad4383e`; after
   owner approval). Drop-downs for gear Module and Pressure Angle, Chain Standard and Belt Profile
   (`gcodekit6_designer::standards`); Visualizer stock edge lines and "Show Edges Only". Not ported:
   the fork's "Standard" scaling check and its Library rename.
8. `1603ad60`: README and STATS refreshed.

### Fixes from CI (source D)

- `b3185d63`: serde_json bumped to 1.0.157 for RUSTSEC-2026-0649, -0650 and -0659, after the
  Dependency Audit job failed on `1603ad60`.
- `2353f7fb`: matching CHANGELOG entry.

### Fixes from review (source C): `d0fce8d4`

| Copilot finding | Fix |
|---|---|
| Shade moves skip the machine-limit check | Shade fills outside the limits raise the out-of-limits warning |
| Generate G-Code on a masked image burns the whole image | Mask applied; toolpath preview leaves out mask boundaries (`is_clipping_mask`) |
| Feed rate 0 produces `F0`, which GRBL rejects | Feed and travel rates have a 1 mm/min minimum |
| Shade inherits offset/fillet/chamfer/Keep original but engraves the raw path | Effects baked into the Shade; Keep original dropped |
| Rotated Shades hit-tested on their unrotated box | Hit-testing uses the drawn fill |
| Mask texture paints outside the image box | Picture clipped to the image box |
| Stock edge generation has no memory cap or cancel | Capped at `MAX_EDGE_POINTS` (map coarsened), stops on cancel |
| Preview and export disagree on mask boundaries | Covered by the second row |

## PR 126: open-polyline offset (opened 03:26 UTC, merged 04:56 UTC)

- `60e515a8`: plan step 3 (gap 3, fork `3b8dea4` `offset_open_points`; source A, after owner
  approval). An open single-piece path offsets to a parallel polyline, positive to the left of the
  drawing direction, corners on the bisector capped at 4x the distance; new `ops::can_offset`.
  `test_offset_open_path.rs` now checks the parallel polyline instead of an unchanged path.
- `bd6e7cc8`: source C, the four Copilot comments on PR 126:
  1. Corners past the 4x limit are bevelled so both legs stay parallel to the source.
  2. The offset is cached per source points and distance instead of rebuilt on every repaint.
  3. Hit-testing uses the drawn outline and the kept original, not the old position.
  4. Offset and Chamfer previews are built from the effective shape.

## Verification at merge

- PR 125: nextest 1699 passed, 1 skipped; doc tests 24 passed.
- PR 126: nextest 1711 passed, 1 skipped.
- CI green on both PRs' last commits.
- Not verified: no manual run of the new features in the app; the PR testing instructions list
  the manual checks.

## Left open

- Window-size memory from gcodekit5: not scheduled (D-10 kept).
- `ReplyLedger` and related functions in `gcodekit6-communication` are only called from tests;
  flagged, not removed.
