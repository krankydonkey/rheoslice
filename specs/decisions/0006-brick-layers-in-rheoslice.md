# ADR-0006: Brick layers live in rheoslice as a slicer stage on reconstructed toolpaths

- **Status:** Accepted (2026-12-22)
- **Supersedes:** ADR-0005 (brick layers in an OrcaSlicer fork)

## Context
ADR-0005 put brick layers in a C++ OrcaSlicer fork because the user wanted a real slicer
implementation rather than a post-processing script. On review, the difference that
matters is *what the code operates on*, not where the toolpaths came from:
- A post-processing script edits G-code text without a geometry model.
- A slicer stage works on a full toolpath model (paths, widths, heights, roles, layers).

rheoslice already rebuilds that model from Orca G-code (`rheo-intent`), with every layer
in memory. So the brick stage can be a real slicer stage that is written once, fed today
from reconstructed toolpaths and later from our own pipeline, without forking a large
C++ codebase. It also avoids Orca's "one print Z per layer" architecture, which was the
hardest integration point in ADR-0005.

## Decision
1. Brick layers are a **rheoslice stage (`rheo-brick`) operating on the toolpath IR**. The
   IR comes from reconstructed Orca G-code now, and from our own pipeline if the
   ADR-0004 gate says to build it. The stage owns: raised/normal loop assignment,
   height maps over layers n−1/n/n+1, per-segment Z and bead height, splitting (ADR-0002),
   slope fallback, raised-last ordering, and seam placement at split points.
2. Reordering breaks the travel moves Orca planned, so rheoslice **re-plans travel**:
   travel paths, retract/unretract, wipe and Z-hop (new crate `rheo-travel`, reused by our
   own pipeline later).
3. **Loop recovery:** start with Orca's Classic wall generator (outer/inner tags plus nesting
   give each loop's index). Add Arachne once recovery of variable-width loops is reliable.
4. **Fallback if loop recovery is unreliable:** get Orca to emit metadata (loop index,
   island ID, region type) as comment tags. Prefer an upstream Orca PR; use a minimal
   fork only if that stalls. The brick logic stays in Rust either way.
5. Offering brick layers to OrcaSlicer itself (a C++ port) is optional and later, after
   validation on the reference printer.

## Accepted losses (vs. an in-slicer implementation)
- No changes to Orca's wall geometry: no adding/removing loops to fit the alternating
  pattern, no re-spacing, no moving the infill boundary. E (and so bead width) can still be
  adjusted.
- The infill sandwich (BRICK-008, v2) needs infill regenerated, so it waits for our own
  pipeline.
- Orca's preview and time/filament estimates show the unmodified print. Check results in
  a G-code viewer; rheoslice's report gives the corrected estimates.

## Consequences
- Back to two repositories: `rheoslice` and `rheoslice-kalico`. No OrcaSlicer fork unless
  the fallback needs one.
- The compensator may change Z, bead height and in-layer order **for wall loops only, and
  only when brick layers are enabled**. All other paths stay geometry-locked, except their
  travel moves, which are re-planned.
- If the accepted losses turn out to matter (e.g. parity problems with Orca's wall
  count), that's evidence for the ADR-0004 gate.
