<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# CLAUDE.md

@AGENTS.md

## Claude Code

The rest of this file is what only Claude Code needs on top of `AGENTS.md`.

### Memory

The standing decisions and the working rules live in `.claude/memory/`,
tracked in git; read the index first.

@.claude/memory/MEMORY.md

A new learning is a new file there with an index line, committed with the
change that taught it (`memory-lives-in-repo.md`). Never keep one as a
per-user note.

### Hooks (`.claude/settings.json`)

| Hook | When | What |
|---|---|---|
| `no_attribution_guard.sh` | before Bash | refuses a commit, tag, PR, issue or release text with AI attribution |
| `block_dangerous.sh` | before Bash | refuses a recursive forced delete, a force push to `main`, a deleted tag, a dropped database, `migrate --force`, `--no-verify`, `--admin`, an unsigned commit or tag |
| `conflict_markers_guard.sh` | before Bash | refuses a commit while a staged file holds a conflict marker |
| `env_guard.sh` | before Bash, Read, Edit, Write | keeps `.env` files out of the session and out of git |
| `generated_file_guard.sh` | before Edit, Write | refuses hand edits of lockfiles, vendored specs, schema dumps, framework skills, build output and `@generated` files |
| `format_edit.sh` | after Edit, Write | rustfmt for `.rs`, `vp check --fix` for TypeScript and CSS, shellcheck for `.sh` |
| `versions_guard.sh` | after Edit, Write | npm versions exact or caret, and the toolchain pins agree with `docs/VERSIONS.md` |
| `session_start_issues.sh` | session start | the open issues with their relationships, git status, the last commits |

A hook that blocks says why; fix the cause, never route around it. When the
permission system refuses a command, say so.

### Skills

- `/next-task` turns the top issue into a plan, `/phase-status` shows where
  things stand, `/phase-done` closes an issue out, `/release` walks a cut.
- `/requirement-lookup` quotes the draft requirements and flags the gaps,
  `/owasp-lookup` quotes OWASP from the vendored copies, `/db-migration`
  writes a forward migration with the Laravel for Rust CLI.
- The eight framework skills under `.claude/skills/` are symlinks to
  `.agents/skills/`, shipped with the scaffold; never edit them.

### Agents (`.claude/agents/`, all on Opus)

`spec-researcher`, `requirements-researcher`, `implementer`,
`ui-implementer`, `test-writer`, `security-reviewer`, `ui-reviewer`. Start
workers with the Agent tool (`model: 'opus'`), never the Workflow tool. Each
gets its own worktree under `.claude/worktrees/<name>` and its own scratch
subfolder. A worker writes its long report to a file; the read-only
agents (`spec-researcher`, `requirements-researcher`, `security-reviewer`,
`ui-reviewer`) return theirs in the final message and the orchestrator
saves it.

### MCP servers (`.mcp.json`)

| Server | Use |
|---|---|
| `context7` | current documentation of a library; the pinned version in `docs/VERSIONS.md` and the bundled Laravel for Rust docs still decide |
| `playwright` | drive the app in a browser for UI checks and journeys |
| `postgres` | read-only look at the **local development** database, as a read-only database user from the `OPENCASH_MCP_PG*` environment variables; never a production or customer database |
| `mollie` | disabled by default. Mollie's hosted server signs in with OAuth and can create payments; enable it only for a Mollie test-mode organisation |
