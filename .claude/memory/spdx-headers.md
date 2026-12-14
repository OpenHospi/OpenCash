---
name: spdx-headers
description: Every hand-written file opens with SPDX-FileCopyrightText: OpenHospi and SPDX-License-Identifier: AGPL-3.0-only; Markdown as HTML comments after front matter
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every hand-written file carries

```text
SPDX-FileCopyrightText: OpenHospi
SPDX-License-Identifier: AGPL-3.0-only
```

in its own comment syntax: `//` in Rust and TypeScript, `#` in shell, TOML
and YAML, `<!-- -->` in Markdown (after any front matter). JSON, lockfiles,
generated and vendored files carry none.

**Why:** owner decision with the licence ([[licence-agpl-cla]]), the form of
the reference repositories.

**How to apply:** `.claude/rules/comments.md`, the header section.
