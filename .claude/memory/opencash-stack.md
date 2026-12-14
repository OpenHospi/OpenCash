---
name: opencash-stack
description: Stack: Laravel for Rust (laravel-rust 0.3, beta, Axum and Tokio), Inertia v3 + React 19 + TypeScript + Tailwind 4, Vite Plus, npm, PostgreSQL; scaffolded with Laravel CLI 0.5.5 (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash is built on the official Laravel for Rust (crate `laravel-rust`
0.3, beta, on Axum and Tokio), with Inertia v3, React 19, TypeScript and
Tailwind 4 on the frontend, Vite Plus (`vp check` lints and formats), npm as
the package manager and PostgreSQL. The scaffold came from
`laravel new opencash --rust` with Laravel CLI 0.5.5. Rust 1.100.1 and Node
26.15.0 are pinned (`docs/VERSIONS.md`).

**Why:** owner decision, 2026-12-14.

**How to apply:** follow `.claude/rules/laravel-rust.md`; answer framework
questions from the docs bundled in the installed crate. npm, not pnpm.
Related: [[laravel-rust-is-beta]].
