# Spec process

This project is spec-driven: no production code is written for a feature until its
spec has reached **Approved**.

## Pipeline

1. **Vision** (`00-vision.md`): why the project exists, who it's for, and what's out of scope.
2. **Requirements** (`01-requirements.md`): testable statements in EARS form, each with an ID.
3. **Feature specs** (`features/*.md`): one per major capability: behaviour, model, acceptance criteria.
4. **Architecture** (`02-architecture.md`): crates, data flow, key types.
5. **Tasks** (`03-tasks.md`): ordered implementation slices. Each task cites the requirement IDs it satisfies.
6. **Decisions** (`decisions/NNNN-*.md`): ADRs for choices that are expensive to reverse.
7. **Research** (`research/*.md`): findings about external systems (firmware, materials), with sources
   and a note on whether each fact was checked in source code or taken from docs.

Current state and next steps: `STATUS.md`. Open questions live in `questions.md`. A requirement that depends on an unanswered
question is tagged `[Q-n]` and cannot be approved until that question is answered.

## Status markers

`Draft` → `Review` → `Approved` → `Implemented` (all tests for its acceptance criteria pass).

## Requirement ID prefixes

| Prefix | Area |
|---|---|
| CORE | Mesh import, slicing, toolpath generation |
| FLOW | Rheological flow model and extrusion compensation |
| BRICK | Brick layers (z-staggered perimeters) |
| MOTION | Firmware motion-planner simulation |
| GCODE | Output and firmware dialects |
| PROF | Printer/filament/process profiles |
| UI | User interfaces (CLI, GUI) |
| PERF | Performance |
| VAL | Validation and calibration |
