---
name: tk
description: Use when planning, tracking, or resuming work in projects using tk.
---

Reuse open tasks (`tk`, `tk show REF`). Split the active milestone into
independently verifiable outcomes, not implementation steps.

- `tk add "Outcome" -d "How to verify it"`
- `tk note REF "Progress, blocker, next action"` before switching away.
- `tk done REF "Result and evidence"` after verification.

Defer tangents unless they block the goal. After each task, recheck
the goal before choosing the next task from `tk ls -r`.
