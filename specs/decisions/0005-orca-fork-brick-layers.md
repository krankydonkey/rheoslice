# ADR-0005: Brick layers start in a project-owned OrcaSlicer fork (C++)

- **Status:** Superseded by ADR-0006 (2026-12-22). Kept for the record.
- **Supersedes:** ADR-0004 decision 3 (brick layers as a Rust G-code transform)

## Context
ADR-0004 first placed brick layers in the compensator, as a transform on Orca G-code. The
user prefers a real slicer implementation over post-processing. Brick layers need control
over perimeter generation, per-loop Z and bead height, loop splitting and in-layer
ordering, which a slicer has natively and a G-code transform can only approximate.

## Decision
1. Create a **project-owned OrcaSlicer fork** (`rheoslice-orca`, AGPL-3.0, based on
   OrcaSlicer ≥ 2.5.0).
2. Implement brick layers there, in C++, inside Orca's perimeter generation and G-code
   export, to the BRICK spec (BRICK-001…009, ADR-0002). Start by evaluating Orca PR #8181 /
   "Stagger Perimeters": build on it if it's a sound base (crediting its authors),
   otherwise start fresh.
3. When it works on the reference printer, **contribute it upstream** to OrcaSlicer.
4. Then **port it to Rust** (`rheo-brick`) for our own pipeline, with the fork's fixtures
   and outputs as the test oracle.
5. The fork also emits **extra G-code comment tags** (per-segment bead height, raised-loop
   flag, loop index; exact set in GCODE-005), so the compensator can recover intent exactly
   for files from our fork. Tags are designed to be upstreamable too.

## Consequences
- Three repositories: `rheoslice` (Rust, AGPL-3.0), `rheoslice-kalico` (GPL-3.0),
  `rheoslice-orca` (AGPL-3.0). We own rebasing both forks.
- C++ work comes earlier than planned. Orca's build (CMake, its bundled dependencies, a
  long first build) needs to be set up on the dev machine and in the fork's CI.
- The compensator stays a pure retime/re-extrude tool: geometry is locked for all paths
  (the ADR-0004 brick exception is removed).
- Until upstream accepts the feature, users who want brick layers need our Orca fork build.
- Owning an Orca fork also makes a deeper integration possible later (calling the Rust
  core through `rheo-ffi`). That's not planned. The plugin stays the stock-Orca route.
