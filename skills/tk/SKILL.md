---
name: tk
description: Use when planning, tracking, or resuming work with tk.
---

Check open tasks with `tk` and read relevant ones with `tk show REF`.
Reuse existing tasks. Split the active milestone into outcomes you can
verify separately, not implementation steps.

- `tk add "Outcome" -d "How to verify it"`
- `tk note REF "What changed and what remains"` when pausing unfinished work.
- `tk done REF "Result and evidence"` after verification.

Defer tangents unless they block the goal. After each task, check
what remains of the user's request. If there's more to do, use
`tk ls -r` to find the next in-scope task.
