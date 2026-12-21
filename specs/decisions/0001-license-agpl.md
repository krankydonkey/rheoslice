# ADR-0001: License AGPL-3.0, porting allowed

- **Status:** Accepted (2026-12-21)

## Context
OrcaSlicer, PrusaSlicer and Slic3r are AGPL-3.0. They contain mature, hard-won
implementations (Arachne, supports, seam placement, gap fill) that would take a long time
to reproduce clean-room.

## Decision
rheoslice is licensed AGPL-3.0-or-later. Algorithms may be translated from those
projects into Rust. Ported files carry the original copyright notices plus a note
naming the source file and commit.

## Consequences
- Fastest route to Orca-class features.
- Every distribution (including network use) must offer source under the AGPL.
- Dependencies must be AGPL-compatible (MIT/Apache/BSD/LGPL/GPL-3 are fine).
