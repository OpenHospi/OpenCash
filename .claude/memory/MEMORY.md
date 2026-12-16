<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Memory index

One line per memory, one fact per file. OpenCash's own decisions come first, then the working rules carried over from the owner's other repositories.

## OpenCash

- [opencash-purpose](opencash-purpose.md): OpenCash is free accounting software (boekhouding) offered as a service at opencash.nl for Dutch verenigingen with commissies, mainly student associations; repo OpenHospi/OpenCash (owner 2026-12-14)
- [verenigingen-only](verenigingen-only.md): OpenCash is for verenigingen only (mainly studie- en studentenverenigingen), never stichtingen, BVs, other legal forms, ZZP or eenmanszaak; Dutch market only; verenigingen without KvK registration may join without the check (owner 2026-12-14)
- [target-audience-student-associations](target-audience-student-associations.md): The main audience is studie- en studentenverenigingen; the motto is "Voor studenten, door studenten." (owner 2026-12-14)
- [free-forever-donations](free-forever-donations.md): OpenCash is free forever, financed by donations: never subscriptions, paid plans, paywalls or feature tiers; Mollie is never used to bill OpenCash customers; donations via Open Collective through a fiscal host, which one is open (owner 2026-12-14, 2026-12-15)
- [reports-only-no-filing](reports-only-no-filing.md): OpenCash only reports figures and overviews for BTW, VPB and the jaarrekening; it never files aangiftes with the Belastingdienst, so no Digipoort or SBR filing integration (owner 2026-12-14)
- [requirements-are-draft](requirements-are-draft.md): The requirements are a draft still being gathered and docs/ARCHITECTURE.md is concept v0; never invent or complete a requirement, flag it and ask the owner
- [opencash-stack](opencash-stack.md): Stack: Laravel for Rust (laravel-rust 0.3, beta, Axum and Tokio), Inertia v3 + React 19 + TypeScript + Tailwind 4, Vite Plus, npm, PostgreSQL; scaffolded with Laravel CLI 0.5.5 (owner 2026-12-14)
- [laravel-rust-is-beta](laravel-rust-is-beta.md): laravel-rust is 0.x beta: pin it, upgrade in its own PR with the bundled upgrade guide, report framework defects upstream; the beta is accepted with no extra rules (owner 2026-12-14)
- [npm-caret-ranges-allowed](npm-caret-ranges-allowed.md): package.json may use caret ranges as the Laravel scaffold does; the lockfile and npm ci pin; wider ranges and tags refused (owner 2026-12-14)
- [hosting-hetzner-eu](hosting-hetzner-eu.md): OpenCash is hosted at Hetzner in the EU; the landing page and the app are one Laravel for Rust app (owner 2026-12-14)
- [backups-two-hetzner-locations](backups-two-hetzner-locations.md): Encrypted backups in two Hetzner locations, Germany and Helsinki; retention follows OpenCash's own schedule, not the bewaarplicht (owner 2026-12-14, 2026-12-15)
- [licence-agpl-cla](licence-agpl-cla.md): Licence AGPL-3.0-only, copyright holder OpenHospi; contributions under a CLA so dual licensing stays possible (owner 2026-12-14)
- [spdx-headers](spdx-headers.md): Every hand-written file opens with SPDX-FileCopyrightText: OpenHospi and SPDX-License-Identifier: AGPL-3.0-only; Markdown as HTML comments after front matter
- [repo-english-ui-multilingual](repo-english-ui-multilingual.md): Repository text is English; the UI and landing page are Dutch and English, no German planned, Dutch by default, each user picks; the owner writes Dutch and English mixed (owner 2026-12-14)
- [brand-identity](brand-identity.md): OpenCash has its own brand, direction "B · Euro": open ring reading O, C and €; cobalt #1838F0, coral #FF6B4A (fill only), Plus Jakarta Sans; assets/brand/tokens.css is the colour source; never OpenHospi teal (owner 2026-12-14)
- [ui-shadcn-base-ui](ui-shadcn-base-ui.md): The UI is built on shadcn/ui with Base UI primitives, the app shell from shadcn's sidebar block, components added with npx shadcn add, themed with assets/brand/tokens.css (owner 2026-12-16)
- [sign-in-email-first](sign-in-email-first.md): Sign-in starts with the e-mail address and routes a verified domain to the vereniging's OIDC issuer; each vereniging has its own sign-in link; otherwise a passkey; full-ledger roles add a passkey or security key, never TOTP; no passwords, magic links or SAML (owner 2026-12-14, 2026-12-15)
- [member-single-factor-scope](member-single-factor-scope.md): A member signed in with one factor (Congressus amr pwd) only submits and reads own declaraties and sees the own commissie budget total; anything more needs a passkey or an issuer amr of mfa, hwk or swk; one account per vereniging (owner 2026-12-15)
- [admin-never-reads-ledger](admin-never-reads-ledger.md): The platform admin dashboard shows metadata only and can never read a tenant bookkeeping: own role and DB user, per-tenant envelope encryption, no support access (owner 2026-12-14, 2026-12-15)
- [owner-code-is-openhospi](owner-code-is-openhospi.md): Code the owner brings from their own earlier work is copyright OpenHospi, gets only the OpenHospi AGPL header and no origin notice (owner 2026-12-14)
- [no-private-projects-in-repo](no-private-projects-in-repo.md): Never name, path or describe the owner's private projects, or any local path, in this public repo (owner 2026-12-14)
- [financial-year-and-board-periods](financial-year-and-board-periods.md): Own 12-month boekjaar start per vereniging, asked at signup with no default; a bestuursperiode may cross two boekjaren, with a handover report and the wissel checklist (owner 2026-12-14, 2026-12-15)
- [fiscal-scope](fiscal-scope.md): Fiscal scope is BTW, VPB and the jaarrekening; no payroll, loonaangifte, kansspelbelasting or ANBI; a register of payments to people warns at the vrijwilligersregeling limits (owner 2026-12-14, 2026-12-15)
- [bank-manual-upload-first](bank-manual-upload-first.md): Bank data by manual statement upload from every bank that serves verenigingen, camt.053 for all and MT940 only for bunq, only the penningmeester imports, lines wait in a Te verwerken list; PSD2 is future work (owner 2026-12-14)
- [tenant-key-model-option-b](tenant-key-model-option-b.md): Not zero-knowledge: per-vereniging AES-256 keys wrapped by self-hosted OpenBao, usable by the app, never by admins (owner 2026-12-14)
- [encryption-scope](encryption-scope.md): Encrypted per tenant - text, names, IBANs, person fields, documents, credentials; blind indexes only on IBAN, invoice number, member number and e-mail address; amounts stay plaintext bigint cents so the database checks the balance (owner 2026-12-15)
- [openbao-single-server](openbao-single-server.md): OpenBao runs on one small server that unseals itself with a static key held only there; for now only the owner has root and keeps the offline copies; the unseal key never goes into a backup; no Shamir, cluster or HSM plan; recorded ASVS 13.3.1 and 13.3.3 level 3 deviation (owner 2026-12-15)
- [no-support-access](no-support-access.md): The OpenCash team has no path into a tenant bookkeeping, not even temporary or with consent; break-glass is not built; for support the penningmeester shares their own screen (owner 2026-12-15)
- [justice-demands-and-legal-hold](justice-demands-and-legal-hold.md): Every demand is checked first and only what is compelled is given; bookkeeping data only with a rechter-commissaris authorisation; no notice for Sv 126n, 126na, 126nc to 126ni; AWR art. 48 told to the vereniging first; one fixed sentence about deletion; the software builds nothing (owner 2026-12-15)
- [verwerkersovereenkomst-and-processors](verwerkersovereenkomst-and-processors.md): Own verwerkersovereenkomst in docs/legal/ modelled on Decision (EU) 2021/915, Dutch binding, no lawyer for now; two bestuursleden accept with a register check; legitimate interest for signups and accounts; sub-processors Hetzner, Google Workspace and Sentry in the stichting's name (owner 2026-12-15)
- [core-then-pilot](core-then-pilot.md): Build the core first (v0.1.0), then pilot with two or three verenigingen (v0.2.0), then the rest (v0.3.0); keep every design simple enough for a small volunteer team (owner 2026-12-15)
- [post-quantum-required](post-quantum-required.md): Post-quantum safety is a hard requirement: hybrid TLS X25519MLKEM768, AES-256-GCM at rest, ML-DSA (FIPS 204) signatures (owner 2026-12-14)
- [chart-of-accounts-rgs](chart-of-accounts-rgs.md): Accounts carry RGS codes that drive reports plus a decimal account number (one length per vereniging, default 4; rubriek 7 only inkoopwaarde); curated default of 85 accounts, about 72 on, for student associations (docs/research/default-chart-of-accounts.md); reservations are bestemmingsreserves; the penningmeester enables, adds, renames, renumbers, disables (owner 2026-12-14)
- [commissies-as-cost-centres](commissies-as-cost-centres.md): Commissies are cost centres (dimensions) in one ledger with per-year net budgets and per-commissie roles; a commissie may have its own kas or bank account, still the vereniging's (owner 2026-12-14, 2026-12-15)
- [onboarding-review](onboarding-review.md): A new vereniging starts at once as pending; invitations, e-mail and integrations wait for the OpenCash team (1 working day); KvK plus Congressus only moves an application up the review queue; never an automatic rejection; one administration per KvK number (owner 2026-12-14)
- [integrations](integrations.md): Integrations: Mollie (own payments), Congressus (sign-in, members, contributie and SEPA direct debit which Congressus makes, groups proposing roles, optional API key; no declaraties in Congressus), bank statements by upload first, PSD2 later (owner 2026-12-14)
- [kvk-check-provider](kvk-check-provider.md): KvK check at onboarding uses free.bedrijfsdata.nl now (only type Rechtspersoon and active, it cannot tell a vereniging apart); OpenKvK v3 later adds the rechtsvorm so only verenigingen pass; one provider trait
- [rules-as-code](rules-as-code.md): Rules of the Belastingdienst and other bodies are vendored and turned into generated Rust (rules as code), each rule with its source and validity period
- [observability-sentry-eu](observability-sentry-eu.md): Errors and traces go to Sentry org stichting-openhospi in the EU region (de.sentry.io); never send ledger data, amounts tied to people, or personal data (owner 2026-12-14)
- [people-decide-opencash-reminds](people-decide-opencash-reminds.md): People decide, OpenCash reminds: refuse only where the law or double entry requires it, otherwise warn with an override and a reason; checklists are ticked by people (owner 2026-12-15)
- [retention-and-exit](retention-and-exit.md): Each boekjaar kept 7 years plus 1 export year, current documents longer; leaving is an own end date, 30 days read-only, then deletion with the key first and done after the last backup; 90 days after the liquidation ends; early deletion suspended, never refused (owner 2026-12-15)
- [milestones-only-no-board](milestones-only-no-board.md): OpenCash plans with GitHub milestones and issues only; no project board (owner 2026-12-14)
- [reference-repositories](reference-repositories.md): The owner's earlier projects are read-only prior art for process and tooling, never the oracle, and are never named or pathed in this repository

## Working rules

- [act-on-the-named-scope](act-on-the-named-scope.md): A bulk action on issues, PRs or repositories covers only the repository or set the owner named
- [active-milestone-only](active-milestone-only.md): Every workable issue goes into the release milestone being worked now; a far milestone only holds work blocked on another release or upstream
- [autonomous-loop](autonomous-loop.md): The orchestrator never stops just to wait; it keeps working the issue list while PRs drain and answers its own questions from the sources, the code and the tracker
- [concurrent-sessions-shared-tree](concurrent-sessions-shared-tree.md): Several sessions and agents may share this checkout: stage and commit explicit paths only, check the branch before committing, and give parallel agents worktrees
- [decide-dont-ask](decide-dont-ask.md): Decide engineering, tracker, milestone and release questions yourself and act; never hand the owner a command you can run; product requirements, brand and legal acts stay the owner's
- [design-record-updated-in-the-same-turn](design-record-updated-in-the-same-turn.md): A decision that changes a design is written into docs/ARCHITECTURE.md, the issue and every affected issue in the same turn it is made
- [design-everything-first](design-everything-first.md): Design and decide every screen, role view and flow of every milestone before building, so the core never needs a refactor; milestones set only the build order (owner 2026-12-16)
- [ui-less-text](ui-less-text.md): Less is more in the UI: no explanatory text a page works without; a needed explanation goes behind a shadcn Tooltip or info icon (owner 2026-12-16)
- [least-code](least-code.md): As little code as possible that does as much as possible: no stubs, no functions that only wrap another, no legacy support, let PostgreSQL, the framework and the browser do the work (owner 2026-12-15)
- [tests-apart-from-code](tests-apart-from-code.md): Rust tests live in tests/it/<topic>.rs, one test binary per crate; only a private rule gets src/<module>/tests.rs behind one line, #[cfg(test)] mod tests; never a test body between the code (owner 2026-12-15)
- [efficiency-first-rust](efficiency-first-rust.md): Stable, fast and low on CPU, RAM and storage; idiomatic Rust without needless clones, allocations or forwarding layers
- [en-route-findings-always-filed](en-route-findings-always-filed.md): Every finding outside the task gets a tracker issue, and a tractable one is fixed in the same branch; filing is the record, never a parking lot
- [env-file-workflow](env-file-workflow.md): A session never reads or edits the local environment file; a change that adds, renames or retires a variable edits .env.example and the report names the variables the owner must set
- [file-upstream-reports](file-upstream-reports.md): Defects, contradictions and silences in a published source or in Laravel for Rust are drafted for the upstream's own tracker after an independent re-check; posting is the owner's call
- [findings-drive-redesign](findings-drive-redesign.md): A real scenario or test the design cannot handle is a design finding, never something to work around in a fixture or probe
- [lean-comments-no-history](lean-comments-no-history.md): Comments are rare, short and describe only the code as it is; never history or the former design; a changed comment is rewritten whole
- [memory-lives-in-repo](memory-lives-in-repo.md): Every learning is a tracked file in .claude/memory/ with an index line in MEMORY.md, never a per-user note
- [mermaid-diagrams](mermaid-diagrams.md): Every diagram is a mermaid block, never ASCII art; render each fence before a pull request
- [never-delete-tags](never-delete-tags.md): A pushed release tag is never deleted or moved; a wrong tag is superseded by the next patch version
- [new-design-no-legacy](new-design-no-legacy.md): In a redesign, build the new design in full and keep nothing of the old one; never relay a "kept for compatibility" choice to the owner as a question
- [next-milestone-always](next-milestone-always.md): Keep a next milestone open, with a due date, after the active one so work that cannot finish in time has a home
- [no-ai-attribution](no-ai-attribution.md): No AI or Claude attribution anywhere: no Co-Authored-By trailer, no Generated-with footer, no robot emoji, in commits, PRs, issues, releases or code; enforced by no_attribution_guard.sh
- [no-ai-tells-in-prose](no-ai-tells-in-prose.md): Issues, PR bodies, comments and pages are written the way a person writes to a colleague; the AI words, transitions, hedges and padding in writing-style.md are banned
- [no-compat-shims](no-compat-shims.md): Refactors break internal APIs freely and leave nothing of the old shape: no deprecated aliases, shims, stubs or legacy modules; a removal aid lives one release only
- [no-half-solutions](no-half-solutions.md): Build every issue the proper way it asks for; validate the need against its consumer first; never shape a design to dodge a version bump
- [no-lint-suppressions-in-source](no-lint-suppressions-in-source.md): Never silence a lint with #[allow] or #[expect] in production code; fix the code; suppressions are for test files only, with a reason
- [no-personal-data-in-requests](no-personal-data-in-requests.md): No session or worker sends the owner's name, e-mail or other personal contact to an external service, User-Agent included; use a neutral agent string such as opencash-check
- [no-stacked-prs](no-stacked-prs.md): Never stack a PR on another open PR's branch; land one at a time, or let the top PR carry the stack and close every issue it delivers
- [no-unencrypted-db-traffic](no-unencrypted-db-traffic.md): No shipped config, compose file or deployment connects to PostgreSQL without TLS and a verified server certificate
- [no-vague-later](no-vague-later.md): Never file or describe needed work as "later": plan it into the current milestone and order it by real dependencies
- [no-workflows-for-workers](no-workflows-for-workers.md): Start workers with the Agent tool only, never the Workflow tool, because a workflow agent cannot be messaged
- [official-cli-tooling-first](official-cli-tooling-first.md): Use the official CLI for every artefact a tool manages (laravel make:migration, laravel make:*, cargo add, npm install, gh) instead of doing it by hand
- [official-specs-lead](official-specs-lead.md): The official sources (Dutch law, Belastingdienst, SBR, OWASP, IETF, OpenID, NIST, provider API docs, the bundled framework docs) lead every design; the architecture document only records
- [one-milestone-at-a-time](one-milestone-at-a-time.md): Every worker works the current release milestone until it is cut; an issue found en route goes in the current milestone and is fixed before the cut
- [owner-work-style](owner-work-style.md): Research first, evidence-based, from first principles; foundational decisions confirmed before code; defer nothing
- [pr-auto-merge](pr-auto-merge.md): Arm every pull request with gh pr merge <n> --auto the moment it opens, as its own command; never --admin; watch it until merged
- [pr-backlog-discipline](pr-backlog-discipline.md): Several open PRs are fine when each merges cleanly: parallel PRs touch disjoint files, nothing is stacked, every open PR is tracked to its merge
- [recheck-blocked-issues](recheck-blocked-issues.md): Blocked and upstream-report issues are re-checked against upstream on a cadence and the result is applied on the tracker; the open list never only grows
- [release-closes-milestone](release-closes-milestone.md): A release is cut only when its milestone is empty, and the milestone is closed when the release succeeds
- [remove-worktrees-after-merge](remove-worktrees-after-merge.md): Remove a worktree, its local branch and its build output as soon as its PR merges; never one whose worker is still running
- [respond-in-dutch](respond-in-dutch.md): Answer the owner in Dutch in chat; repository text (code, docs, rules, memory, commits, PRs, issues) stays English (owner 2026-12-15)
- [run-commands-yourself](run-commands-yourself.md): Run every needed local command yourself (migrations, builds, installs, checks) instead of handing it to the owner; respect the permission system and the hooks
- [signed-commits-only](signed-commits-only.md): Every commit and tag is signed with the configured key; never turn signing off with commit.gpgsign=false, --no-gpg-sign or --no-sign (owner 2026-12-15)
- [spec-over-test-suites](spec-over-test-suites.md): External test suites and sample files are regression signals, never the oracle; the governing source decides
- [subagent-reports-to-file](subagent-reports-to-file.md): A worker writes its long report to a file in its scratch subfolder; a read-only agent returns it and the orchestrator saves it
- [toolchain-newest-stable](toolchain-newest-stable.md): The Rust toolchain pins the newest stable release and the MSRV is the toolchain minus one minor; an MSRV is only raised
- [verify-before-implementing-old-issues](verify-before-implementing-old-issues.md): Before building an older issue, check it against current main and the current sources; close what is done or obsolete with evidence
- [readme-versions-checked](readme-versions-checked.md): The README's version badges and stack table must match the pinned versions; scripts/checks/readme-versions.sh fails CI on a stale minor, so a bump updates the README in the same PR
- [verify-versions-live](verify-versions-live.md): Verify every crate and npm version, and every claim about a tool's capabilities, against a live source before pinning or writing it down
- [worker-cap-ten](worker-cap-ten.md): Up to 10 implementation workers may run at once, each on disjoint files
- [worker-scratch-subfolders](worker-scratch-subfolders.md): Each worker writes scratch files under its own subfolder of the session scratchpad, checks a file is its own before publishing it, and re-reads every PR body after setting it
- [worker-wait-loops](worker-wait-loops.md): Never poll with a pgrep -f whose pattern the loop contains; run long commands in the background; push a finished branch; stop a process by PID, never pkill
- [workers-never-idle-on-merge-queue](workers-never-idle-on-merge-queue.md): A worker whose PR waits on checks or a queue starts its next independent issue in a fresh worktree instead of waiting
- [workers-on-opus-only](workers-on-opus-only.md): Every subagent runs on Opus, research, planning and review included; never Fable, Sonnet or Haiku as a worker model
- [workers-own-every-open-pr](workers-own-every-open-pr.md): Every worker drives every PR it opened to merge; the orchestrator checks every open PR after each merge and hand-back, a red main first
- [worktrees-in-repo](worktrees-in-repo.md): Every git worktree lives at <repo>/.claude/worktrees/<name>, never as a sibling folder and never in the session scratchpad
