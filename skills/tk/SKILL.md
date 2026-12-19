---
name: tk
description: Use when planning a milestone or sprint, tracking multi-part work, or resuming a task in a project that uses tk.
---

Start with the current goal. Use `tk` to find existing work and
`tk show REF` to recover the details before adding tasks.

Split the active milestone into outcomes you can verify separately.
For example, “resume interrupted uploads” and “retry failed uploads”
can each be tested and closed independently. Keep implementation steps
within the task and distant milestones broad.

- `tk add "Title" -d "Goal and completion criteria"` — capture an outcome.
- `tk note REF "Finding or next step"` — save context another session would need.
- `tk done REF "Outcome"` — close verified work.
- `tk ls -r` — list unblocked tasks.

If a discovery doesn't block the current goal, capture it for later
rather than switching focus. After closing a task, check what remains
against the milestone before choosing the next one.
