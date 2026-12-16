---
name: sign-off-every-commit
description: Every commit carries a Signed-off-by line under the DCO (git commit -s), as well as its signature; the dco CI check refuses a PR without it; bots are exempt (owner 2026-12-16)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Every commit carries a `Signed-off-by: Name <email>` line with the author's
name and e-mail address, which certifies the Developer Certificate of Origin
1.1 (the `DCO` file).

**Why:** owner, 2026-12-16: the CLA is gone and the DCO replaces it
([[licence-mit-dco]]).

**How to apply:** commit with `git commit -s`, still signed
([[signed-commits-only]]) and with no AI attribution. The `dco` job of
`ci.yml` (`scripts/checks/dco.sh`) fails a pull request with a commit that
lacks the line; fix it with `git commit --amend -s` or
`git rebase --signoff <base>` and push with `--force-with-lease`, never on
`main`. Dependabot and other bot commits are exempt.
