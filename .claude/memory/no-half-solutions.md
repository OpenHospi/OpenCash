---
name: no-half-solutions
description: Build every issue the proper way it asks for; validate the need against its consumer first; never shape a design to dodge a version bump
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Build what the issue asks for, the proper way, even when it needs a breaking
change. Before building, trace the requirement to its consumer and confirm
the requested shape is right; if the issue asks for the wrong thing, correct
the issue first.

**Why:** the owner: "we do not want shortcuts or half solutions, we always
do the proper way".

**How to apply:** review PR bodies for a trade-off between the proper way
and a shortcut, and choose the proper way. In OpenCash, "what is needed"
for a product question still comes from the owner
([[requirements-are-draft]]).
