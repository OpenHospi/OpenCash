---
name: never-delete-tags
description: A pushed release tag is never deleted or moved; a wrong tag is superseded by the next patch version
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

A pushed release tag is never deleted or re-pushed, even on the wrong
commit.

**Why:** a tag is a public, immutable record that provenance may reference.

**How to apply:** cut the next patch version instead. `block_dangerous.sh`
refuses tag deletion.
