---
name: release-closes-milestone
description: A release is cut only when its milestone is empty, and the milestone is closed when the release succeeds
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

A `vX.Y.Z` release is cut only when the milestone titled exactly as the tag
holds no open issue or pull request, and that milestone is closed once the
release has succeeded.

**Why:** the owner asked that a release never leave its milestone open.

**How to apply:** `.github/workflows/release.yml` enforces both ends: it
refuses a tag whose milestone is missing or not empty, and closes the
milestone after it publishes the release. After any manual or recovery
release, check that the milestone is closed.
