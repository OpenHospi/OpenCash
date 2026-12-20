<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Issue workflow (the tracker loop)

**The tracker is GitHub Issues on `OpenHospi/OpenCash`: the open issue list
is the work list.** Issue state is edited only with `gh`; never track work
only in chat. Relationships between issues are in `issue-relationships.md`;
`project-board.md` records that there is no board.

## The loop

1. **Orient.** The SessionStart hook prints the open issues, each with its
   `<Type/Priority>`, labels, milestone, sub-issue progress `{k/n}`,
   `child-of #parent` and open `BLOCKED-by`/`blocks` edges. Take the pinned
   issue (the current focus, at most 3) or the one the owner names. Skip an
   issue `BLOCKED-by` an open issue and work its blocker; for a parent, take
   its next open child. Among the rest, `Priority` decides (`Urgent`,
   `High`, `Medium`, `Low`), the oldest first within a priority.

   **Never read an issue with `gh issue view <n> --comments`:** it prints
   nothing for an issue without comments. Every reader uses:

   ```sh
   gh issue view <n> --json title,body,comments \
     --jq '.title, .body, (.comments[] | "--- comment ---", .body)'
   ```

2. **Read the contract.** The body opens with a plain summary (what and why,
   decisions, citations), then `## Acceptance criteria` and an optional
   `## Tasks`. Check that an older issue is still open work against `main`
   and the current sources before building it
   (`verify-before-implementing-old-issues.md`). Work found on the way gets
   its own issue (`scripts/gh/fields.sh new`), linked with
   `scripts/gh/rel.sh`.
3. **Check the requirement.** The requirements are a draft
   (`requirements-are-draft.md`). An acceptance criterion that rests on an
   unsettled requirement is a question on the issue for the owner, never a
   value you pick. Engineering questions the sources settle you decide
   yourself (`decide-dont-ask.md`).
4. **Do the work.** Read the governing source first (`spec-adherence.md`).
   A research issue delivers cited evidence and a recommendation on the
   issue thread. An implementation issue is built as tested increments in a
   worktree under `.claude/worktrees/<name>`.
5. **Record progress on the issue.** Tick verified acceptance criteria
   (`gh issue edit <n> --body-file`), post decisions as comments.
6. **Commit and open the PR.** The body carries `Closes #<n>`, one keyword
   per issue ("Closes #1, #2" closes only #1). A PR that delivers part of an
   issue that must stay open (the repository side of a change finished
   elsewhere) names it with `Refs #<n>` or `Part of #<n>`; the `no-issue`
   label is only for a change no issue tracks. Arm auto-merge as its own
   command, `gh pr merge <n> --auto`, and watch it to the merge
   (`pr-auto-merge.md`).
7. **Close out** with `/phase-done`.

## Type, priority, effort and labels

The type, the priority and the effort are GitHub's own fields, never labels.
The `OpenHospi` organisation defines the issue types `Bug`, `Feature` and
`Task` and the single-select issue fields `Priority` and `Effort`.

| Fact | Where it lives | Values | Command |
|---|---|---|---|
| Type | native issue type | `Bug`, `Feature`, `Task` | `scripts/gh/fields.sh type <n> bug\|feature\|task` |
| Priority | `Priority` issue field | `Urgent`, `High`, `Medium`, `Low` | `scripts/gh/fields.sh priority <n> <value>` |
| Effort | `Effort` issue field | `High`, `Medium`, `Low` | `scripts/gh/fields.sh effort <n> <value>` |

Every issue is filed through `scripts/gh/fields.sh new <type> <priority>
<effort> <gh issue create args…>`, never a bare `gh issue create`. An issue
that arrives without the three (a scheduled lane filed it) gets them from
whoever picks it up, first.

`Urgent` is drop everything, `High` the current focus, `Medium` normal, `Low`
the backlog. Effort is the filer's estimate: `Low` one sitting, `Medium` one
pull request across areas, `High` more than one pull request or a design to
hold in context.

The type maps to the commit type: a `Bug` is a `fix`, a `Feature` a `feat`,
and a `Task` carries exactly one work-kind label. Labels come from
`.github/labels.yml`, synced by `scripts/gh/labels.sh`:

- **Work kind, on a `Task` only, exactly one:** `documentation`, `chore`,
  `refactor`, `perf`, `test`, `ci`.
- **Area:** `ledger`, `kostenplaatsen`, `members`, `reporting`,
  `rules-as-code`, `tenancy`, `admin`, `auth`, `crypto`,
  `integration:mollie`, `integration:bank`, `integration:congressus`,
  `integration:kvk`, `landing`, `ui`, `accessibility`, `i18n`, `deploy`, plus
  `security` and `dependencies`.
- **Source:** `spec:fiscal` (Belastingdienst, SBR, the Nederlandse
  Taxonomie), `spec:law` (Dutch and EU law), `spec:owasp`, `spec:oidc`,
  `spec:pqc`, `spec:laravel-rust`, and `research` (the deliverable is cited
  evidence).
- **Workflow:** `requirements` (waits on an owner answer about a draft
  requirement), `on-hold`, `blocked-upstream`, the PR escape hatches
  `no-changelog` and `no-issue`, and the triage labels `duplicate`,
  `good first issue` and `help wanted`.
- **Outbound:** `upstream-report`, a defect, contradiction or silence in a
  published source or in the Laravel for Rust framework, drafted for the
  upstream's own tracker (`file-upstream-reports.md`). It carries no
  milestone.

`.github/labels.yml` is the single source: a new label goes into it in the
change that first uses it, a renamed one goes under `renamed:` so issues keep
it, and `scripts/gh/labels.sh` syncs the repository.

## Milestones are releases

A milestone is a release (`vX.Y.Z`) with a due date and one theme of 5 to 25
issues. A release is cut when its milestone holds zero open items. Every
en-route issue goes in the current milestone (`one-milestone-at-a-time.md`,
`active-milestone-only.md`), and a next milestone always exists
(`next-milestone-always.md`).

## The fix-first cadence

An issue filed while working a unit is fixed before the next unit starts.
Filing is the record, never permission to move on. A tractable finding is
fixed in the same branch; separable work becomes a linked issue closed
before the current work advances.

## Branches

`<type>/<kebab-slug>` with the Conventional Commits types `feat`, `fix`,
`chore`, `docs`, `refactor`, `perf`, `test`, `ci`, `build`, `release`. Branch
from `origin/main` in a worktree; never commit from the main checkout and
never force-push `main`.

## Durable versus session-scoped

Issues, git and `.claude/memory/` survive `/clear` and `/compact`; the todo
tool does not. Record progress on the tracker and commit before a session
ends.

## No AI attribution

Commit messages, PR text, issue and comment bodies describe only the change:
no `Co-Authored-By` for an AI, no "Generated with" footer, no robot emoji.
`.claude/hooks/no_attribution_guard.sh` refuses them.
