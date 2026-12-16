---
name: spdx-headers
description: Every hand-written file opens with SPDX-FileCopyrightText: OpenHospi and SPDX-License-Identifier: MIT; Markdown as HTML comments after front matter
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Every hand-written file carries

```text
SPDX-FileCopyrightText: OpenHospi
SPDX-License-Identifier: MIT
```

in its own comment syntax: `//` in Rust and TypeScript, `#` in shell, TOML
and YAML, `<!-- -->` in Markdown (after any front matter). JSON, lockfiles,
generated and vendored files carry none.

**Why:** owner decision with the licence ([[licence-mit-dco]]), the form of
the reference repositories.

**How to apply:** `.claude/rules/comments.md`, the header section.
