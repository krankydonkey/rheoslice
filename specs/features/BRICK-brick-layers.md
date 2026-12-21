# Feature: Brick layers: Draft

## Concept

Within a wall, alternate perimeter loops are **raised by half a layer height**. Only the
*first* layer of a raised loop is thicker (1.5·h). After that, every layer of that loop is
a normal height h, so the whole raised stack stays offset by h/2 from its neighbours.
The final layer of a raised loop is 0.5·h tall, so it finishes level with the
neighbouring loops. The seams between loops at different heights interlock like
brickwork instead of lining up into a single weak plane.

Bead Z-ranges for a wall of N layers with constant h (loop 2 raised, loops 1 and 3 normal):

| Layer | Loops 1, 3 (normal) | Loop 2 (raised) | Raised bead height |
|---|---|---|---|
| 1 (first of wall) | 0 → h | 0 → 1.5h | **1.5h** |
| 2 | h → 2h | 1.5h → 2.5h | h |
| k | (k−1)h → kh | (k−0.5)h → (k+0.5)h | h |
| N (last of wall) | (N−1)h → Nh | (N−0.5)h → Nh | **0.5h** |

Q-BRICK-1 (answered): which loops are raised is configurable. The default is to keep the
outer wall at normal height and raise alternating inner loops.

## Design approach: height from the material below and above

On vertical walls the table above is all we need. On slopes, at top/bottom skins and
where Arachne changes the loop count, a loop doesn't sit neatly on its own loop from the
layer below. So instead of special-casing "first" and "last" layers, the slicer works
out every bead's height from what is physically underneath it and what will be printed on
top of it:

1. **Below.** For each layer, keep a map of where the top of the material is: polygons,
   each tagged with its top Z. The top is z_n for normal material and z_n + h/2 for the
   footprints of raised beads.
2. **Above.** Look ahead one layer to see what will sit on each region: a raised bead,
   a normal bead, top skin, or nothing.
3. A raised segment's **target top** is z_n + h/2. The exception: if what sits above it
   in the next layer is not raised (top skin, a normal loop, or the end of the wall),
   the target top drops to z_n.
4. **Bead height = target top − material top below**, evaluated along the path. A
   segment is split wherever it crosses a boundary in either map. This gives 1.5h, h and
   0.5h in the standard cases, and the right value automatically on slopes and in
   unusual cases.
5. A bead that sits partly on raised and partly on normal material below is a
   mixed-footprint case: use the area-weighted mean height across the bead width (to be
   validated).
6. Extrusion volume follows the per-segment height. This feeds directly into the flow
   model, so a single loop can have different flow along its length.

Note that a normal loop sitting over raised material from the layer below (common on
slopes) becomes a 0.5h bead. Rule 4 handles this without a special case.

### Slopes

- On a slope the loops shift sideways by `h / tan(θ)` per layer. Once that shift is
  around half a line width, a raised loop no longer sits on the raised loop below it. The
  height map still keeps the bead volumes correct, but the interlock gets worse and Z
  jitters.
- Proposed: a *brick slope threshold*. Where the sideways shift per layer exceeds X% of
  the line width, the loops on that stretch of wall drop back to normal layers, with a
  proper end (0.5h) and restart (1.5h) wherever the stretch begins or ends.
  Threshold default: TBD by test prints.
- Where Arachne changes the loop count (thin features, tapering walls), loops are
  assigned to raised/normal by their index counted from the outside. Where a loop is
  added or dropped, it starts or ends using the same height-map rules.

### Print order within a layer (collision avoidance)

The nozzle face is wider than the line. If a raised bead (top at z_n + h/2) is already
down when the nozzle prints a neighbour at z_n, the nozzle plows through it. So within a
layer, **all extrusion at z_n (normal walls and infill) is printed before any raised
extrusion**. Travels leaving a raised loop must not drop below z_n + h/2 until clear of
it.

### Other details to pin down

- **Where bricking starts in a print.** Proposed default: from layer 2 up, so the first
  layer keeps normal squish and bed adhesion.
- **Variable/adaptive layer height.** Make the offset half the *next* layer's height so
  raised tops land mid-layer. The height-map rules handle the rest.
- **Z changes inside a loop.** Rule 3 can lower one part of a raised loop. Either the
  nozzle changes Z partway along the loop, or the loop is split into separate paths
  (Q-BRICK-5).
- **Seams.** Place the seams of raised and normal loops together, so there's one seam
  line on the part.
- **Z-hop / travel.** Each layer now has two print heights; travel moves need to account for both.

## Infill sandwich (v2, Q-BRICK-4 answered 2026-12-21)

Interpretation confirmed; deferred to v2:

```
layer n   : walls | extra inner wall | infill
layer n+1 : walls |      infill (extends into the extra wall's footprint)
```

On alternating layers, one extra internal loop takes up a strip of the infill region. On
the layers in between, infill fills that strip instead, so walls and infill interlock
like fingers. v1 code must leave room for this: the wall/infill boundary may change
from layer to layer.

## Integration path (ADR-0004)

Before building anything, evaluate the existing OrcaSlicer work against this spec:
- Orca PR #8181 ("Brick Layers / Staggered Perimeter"), the JonasMerrell fork PR #7, and the
  "Stagger Perimeters" option seen in nightly builds;
- the GeekDetour BrickLayers post-processing script (GPL-3), as a reference.

Check against BRICK-001…009: 1.5h/0.5h start and end, slopes, partial top skins, Arachne,
print order, splitting.

**Decided route (Q-STRAT-2, ADR-0006):** a slicer stage in rheoslice (`rheo-brick`) that
works on the toolpath IR, not on G-code text. Today the IR is rebuilt from Orca G-code;
later it may come from our own pipeline. The same stage serves both.

1. **Loop recovery** (`rheo-intent`): Orca's outer/inner wall tags separate the walls, and
   nesting (point-in-polygon on closed loops of the same island) gives each loop's index
   from the outside. Classic wall generator first; Arachne later.
2. **Brick stage** (`rheo-brick`): raised/normal assignment, height maps over layers
   n−1/n/n+1 built from the actually printed beads, per-segment Z and bead height,
   splitting (ADR-0002), slope fallback, raised-last ordering, seams at split points.
3. **Travel re-planning** (`rheo-travel`): travel paths, retract/unretract, wipe and Z-hop are
   regenerated for the new order. Travels must not drop below a raised bead's top while
   passing over it.
4. **Flow model**: sees the real bead cross-sections (BRICK-004) in the same run.
5. **Validate** on the reference printer: strength, slope fixtures, surface finish.
6. **Optional, later:** offer the algorithm to OrcaSlicer as a C++ port.

**Fallback** if loop recovery is unreliable: Orca emits loop index, island ID and region
type as comment tags (GCODE-005). Upstream PR first; minimal fork only if needed.

**Accepted losses** (ADR-0006): no changes to Orca's wall geometry or count; the infill
sandwich (BRICK-008) waits for our own pipeline; Orca's preview shows the unmodified print.

## IP

Q-BRICK-3 (answered): the user's research suggests the technique is not fully
patented. The project proceeds on that assumption. FYI: a Bambu Lab forum thread cites
European patent **EP4094924** in connection with brick layers. Worth a quick look before
a public release that includes the feature.
