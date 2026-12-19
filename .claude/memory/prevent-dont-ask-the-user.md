---
name: prevent-dont-ask-the-user
description: Keep it simple for the end user - prevent a problem by design instead of flagging it for the user to sort out; no confirmation step, choice or warning a sensible default makes unnecessary (owner 2026-12-19)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Design every flow so the penningmeester has the least to do and to decide.
Prevent a problem by design rather than detect it and hand it to the user:
an account Ponto reads takes no upload from its start date onward, so no
payment arrives twice, instead of flagging possible duplicates in Te
verwerken. Start from a sensible default the user may change rather than a
step the user must confirm. A warning or a checklist item is for what only a
person can judge, never a substitute for a design that avoids the case.

**Why:** owner, 2026-12-19, on the Ponto and upload overlap: "niet te
ingewikkeld maken voor de eind gebruiker! en dit moet je onthouden", after
an earlier design marked duplicates for the penningmeester to resolve.

**How to apply:** for every design choice, ask first whether the case can
be made impossible or handled by a default; only then warn
([[people-decide-opencash-reminds]]) or ask. Recheck earlier choices
against this when touching them. Companion of
[[simplest-rule-the-law-allows]] and [[ui-less-text]].
