# ADR-0003: Co-design firmware changes on Kalico bleeding-edge-v2

- **Status:** Accepted (2026-12-21)

## Context
Kalico `bleeding-edge-v2` (BE2) has nonlinear PA, extruder/input-shaper sync and smooth
shapers. The user currently runs Kalico `main`, can switch to BE2, and wants rheoslice
to make its own pressure-advance changes, plus acceleration/planner changes if the
model shows they're needed.

## Decision
1. **Reference firmware = Kalico BE2.**
2. rheoslice includes a **firmware workstream**: physics-based PA model(s) and, if
   justified, changes to the planner/acceleration. Both are developed against BE2.
3. **Fork-first** (amended 2026-12-21, was "upstream-first"). rheoslice ships firmware changes
   from a **project-owned Kalico fork** that tracks BE2. Changes are still written so they
   *can* be upstreamed later: small, separate commits, Kalico code style, and features
   that are off by default and enabled by config.
4. **Stock firmware must keep working.** Every slicer feature degrades gracefully to the
   tiers in MOTION-firmware-split.md §5. Firmware extensions are opt-in, and the slicer
   finds out which are available from the printer profile (later: from the plugin).
5. **The slicer's simulator mirrors the firmware exactly** and is checked against real
   Kalico in batch mode (`klippy.py -i in.gcode -o out.serial -d klipper.dict`).

## Consequences
- Firmware code is GPL-3.0 (Kalico's license) and lives in the project's Kalico fork, not in the
  AGPL Rust repo (Q-FW-5).
- Fork-first means we own rebasing onto BE2. BE2 moves, so rebase at a regular cadence,
  and run conformance CI on both the fork and stock BE2.
- Users who want the Extended tier must install our fork; the README must make that trade-off clear.
- The Rust simulator is a clean reimplementation of what the firmware does.
- Kalico versions are a moving target. The printer profile records firmware branch/commit
  and the extensions present, and CI runs conformance tests against pinned Kalico commits.
- BE2 is experimental, with limited support from the Kalico maintainers.
