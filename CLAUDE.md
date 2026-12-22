# rheoslice

A Rust 3D-printer slicer. Its headline features are physics-based flow compensation and
brick layers.

## Working rules

- When resuming, read `specs/STATUS.md` (current state, open decisions, next steps) and
  update it at the end of a session.

- Spec-driven: read `specs/README.md` first. Don't write implementation code for a
  feature whose spec isn't `Approved`.
- When a question in `specs/questions.md` is answered, record the answer and date there,
  then update every spec that depends on it.
- Requirements use EARS phrasing and stable IDs (e.g. `FLOW-012`). Tasks and tests cite those IDs.
