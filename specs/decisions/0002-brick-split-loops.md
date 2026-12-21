# ADR-0002: Split raised loops into separate paths where their height changes

- **Status:** Accepted (2026-12-21). **Revisit later.**

## Context
The height-map rules (BRICK-003) can change the target top Z of part of a raised loop,
for example under a top skin that only partly covers it. There are two options: change
Z partway through the loop, or split the loop into separate paths at the boundary.

## Decision
Split the loop into separate paths, each at a single Z.

## Consequences
- Simpler G-code and planner behaviour. No Z moves while extruding, and no E/mm step
  inside a path (which would hit Klipper's `instantaneous_corner_velocity` junction cap).
- Each split adds a start and an end, i.e. extra seam-like defects. Start/stop pressure
  management (FLOW-008) has to cover them, and split points should be placed where a
  seam is least visible.

## Revisit when
Start/stop defects at split points are measurable on test prints, or the flow model
handles in-path transitions well enough to make continuous Z ramps attractive.
