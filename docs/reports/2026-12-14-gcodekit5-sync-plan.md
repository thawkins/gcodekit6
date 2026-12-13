# gcodekit5 last-50-commits sync check (2026-12-14)

Range checked: gcodekit5 `81a97b2` (2026-11-16) .. `61243d0` (2026-11-23), 50 commits.
Of those, 11 change behaviour; the rest are merges and dependency bumps.

## Coverage

| gcodekit5 change | gcodekit6 status |
|---|---|
| Dep bumps: cavalier_contours 0.9, glam 0.34, fontdb 0.24, gerber_parser 0.5 + gerber-types 0.7, toml 1.1, parking_lot 0.13, dirs 7, raw-window-handle 0.6 | Present (same versions) |
| Dependabot ignores nalgebra >= 0.34 until csgrs updates | Present (`.github/dependabot.yml`) |
| gtk-rs 0.22, gettext-rs 0.8, glow 0.18, libloading, windows-sys, rfd 0.18 | Not applicable (egui/eframe UI, craft-dialogs) |
| 29eb4db, 2719f68 Windows dialog parent for raw-window-handle 0.6 | Covered differently: dialogs take the eframe window as parent (`dialogs.rs` `end_frame`), so no foreign-thread HWND |
| 28d962e, 382c3e0, cf14b8d, 3b5d083 settings change applied only after the controller accepts it; replies matched to lines; stream hands back unread replies | Covered differently: `windows/setting_write.rs` `PendingWrite` writes `$n=v` then `$$` and confirms from the read-back; one worker splitter reads every reply, so no handback is needed; writes are refused while streaming |
| f4aaef4 shared row filter; Retrieve waits for the identity reply (5 s); `$32` silent sync only | Present: `FirmwareSettingRow::matches_filter`, `RETRIEVE_TIMEOUT`, `DeviceType::follow_laser_mode` |
| 81a97b2 translations for new Device Config strings | Not applicable (gcodekit6 strings and catalogs differ) |
| ecf3712 fit a newly loaded program in the selected 2D/3D mode | Present: `refit_pending` uses Top in 2D, IsoSe in 3D |
| c015bab remove stale TODO comment | Not applicable |
| **93148a3, fe958d3 remember window size: open maximized only when no size is saved, save the first maximized size, later starts open at the saved size** | **Missing.** gcodekit6 always opens maximized and restores to a fixed 1280x800; `window_width`/`window_height` were dropped under D-10 (a) as "fields no code read" |

Unrelated finding (not changed): `gcodekit6-communication` `ReplyLedger`,
`send_tagged_command`, `take_reply_tag`/`clear_reply_ledger` and `unread` have no callers
outside tests.

## Decision

2026-12-14: the owner kept D-10. gcodekit6 does not remember the window size, so the plan below is not
scheduled. gcodekit6 already has everything else from this range.

## Plan: window size memory (not scheduled; kept for reference)

1. Decide (owner): restore `window_width`/`window_height`, or rely on eframe's own
   window persistence (`persistence` feature, stored in eframe's app storage). Verify: decision recorded.
2. Add the two keys to `gcodekit6_settings::Config` (`u32`, 0 = not saved) and move them out of
   `test_settings_dropped_keys.rs`. Verify: settings tests pass; an old file with the keys loads the values.
3. `main_viewport(config)`: with a saved size open at that size, not maximized; with none, open
   maximized. Verify: test in `test_smoke.rs` for both cases.
4. On the first frame where the viewport reports maximized (or after 5 s), save the inner size to
   Config once. Verify: unit test on the save decision (size, maximized, elapsed).
5. On exit, save the current non-maximized inner size. Verify: manual run, restart opens at that size.
6. Update CHANGELOG.md and SPEC.md. Verify: `cargo fmt --all -- --check`, clippy, nextest for
   `gcodekit6-settings` and `gcodekit6-ui-egui`.

Estimate: steps 2-6 about 2 hours.
