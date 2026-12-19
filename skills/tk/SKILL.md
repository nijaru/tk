---
name: tk
description: Use when asked to use tk or when planning, executing, or resuming multi-part work in a project that uses tk.
---

Run `tk` to find open work. Read relevant tasks with `tk show REF`.
Reuse matching tasks. For planning-only requests, propose changes without writing.

Split the active milestone into separately verifiable outcomes. If one
part can be accepted while another is blocked, track them separately.
Keep implementation steps within a task and future milestones broad.

- Create missing tasks with `tk add "Outcome" -d "How to verify it"`.
  Add `--after REF` only for a required prerequisite.
- Stay on the selected outcome. Save worthwhile tangents for later
  unless they block it.
- Before switching away from unfinished work, use `tk note REF "…"`
  to record non-obvious progress, blockers, and the next action.
- Verify the outcome before `tk done REF "Result and evidence"`.
  Recheck the requested goal. If unfinished, use `tk ls -r` to choose
  the next in-scope task. If none is ready, report what’s missing.
