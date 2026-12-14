<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# No roadmap board

OpenCash has no GitHub Project (v2) board, and none is created. The plan is
the tracker and its milestones (owner, 2026-12-14: milestones only).

- **The tracker is the issue list** (`issue-workflow.md`): the native issue
  type and the organisation's `Priority` and `Effort` fields carry type,
  priority and effort; labels carry work kind, area and source; native edges
  carry decomposition and sequencing (`issue-relationships.md`).
- **Milestones are the release spine and the public view.** The milestone
  page shows what a release holds and what is done.
- **No status to move.** An issue is open or closed; a pull request that
  names it with `Closes #N` closes it on merge.

If `scripts/gh/project.sh` exists it is a stub that says there is no board
and exits 0. Never create a board, never add OpenCash issues to another
product's board, and never extend the stub into a board client. Should the
owner want a board, that decision rewrites this file first.
