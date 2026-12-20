<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Sentry

OpenCash reports errors, traces and the reports of "Probleem melden" to
Sentry, organisation `stichting-openhospi`, in the EU region
(<https://de.sentry.io>). This page lists every setting OpenCash depends on,
so the organisation can be rebuilt from it. Nothing that names a person, an
amount or a line of the books goes to Sentry (`AGENTS.md`, "Never").

Every API call below works with the `sentry` CLI (version 4) signed in to
the organisation: `sentry api <endpoint>`, relative to `/api/0/`. Read an
object before you change it, and never print a token or a DSN.

## Projects

| Project | Platform | Id | Reports |
|---|---|---|---|
| `opencash-server` | `rust` | 4512600478974032 | the server's failures (`src/app.rs`, `failure_event`) |
| `opencash-frontend` | `javascript-react` | 4512600479170640 | the browser's errors, traces and reports (`resources/js/instrument.ts`) |

The server reads its DSN from `SENTRY_DSN` on the server and names its
environment from `APP_ENV`, `production` on the Hetzner server. The browser's
DSN is the repository variable `VITE_SENTRY_DSN`, built into the assets by
`.github/workflows/release.yml`; its environment is the Vite mode,
`production` for a release build. Both send the release `opencash@<version>`.

Both projects keep Sentry's defaults for data scrubbing: `dataScrubber`,
`dataScrubberDefaults` and `scrubIPAddresses` on.

## GitHub

- The Sentry GitHub integration (id 393048) is installed on the
  `OpenHospi` organisation, and the repository `OpenHospi/OpenCash` is
  connected (Sentry repository id 2201620). Sentry reads the commits of
  `main` through it.
- Code mappings, both to `OpenHospi/OpenCash`, branch `main`, with an empty
  stack trace root and an empty source code root, set up by the owner on
  2026-12-20:

  | Project | Code mapping id |
  |---|---|
  | `opencash-server` | 259341 |
  | `opencash-frontend` | 259342 |

  Empty prefixes work because the paths in a stack trace already start at
  the repository root. The release build compiles the server with
  `--remap-path-prefix=<checkout>/=`, so its frames read `src/...` and
  `crates/...`; a dependency's frame keeps its registry path, which
  `laravel-rust` shortens to the crate's own path and marks as not in the
  app. The browser's source maps name `resources/js/...`
  (`vite.config.ts`, `sourcemapPathTransform`).

  Check them with `sentry api organizations/stichting-openhospi/code-mappings/`.

## Source maps and releases

A release build with the repository secret `SENTRY_AUTH_TOKEN` runs
`@sentry/bundler-plugins` in `vite.config.ts`. It creates the release
`opencash@<version>`, associates its commits through the GitHub
integration, uploads the browser's source maps to `opencash-frontend` and
deletes them from `public/build`, so the release archive holds none.
Without the secret the build makes no source maps and uploads nothing.

The secret is an organisation auth token of `stichting-openhospi`
(Settings, Developer Settings, Organization Tokens), which carries the
scopes the upload and the release need (`org:ci`). Store it as the
repository secret `SENTRY_AUTH_TOKEN` of `OpenHospi/OpenCash`.

## Resolving an issue from a pull request

Write `Fixes <SHORT-ID>` (for example `Fixes OPENCASH-SERVER-1`) in the pull
request's body. The repository squash-merges with the body as the commit
message, so the line lands in the commit on `main`. Sentry links the commit
to the issue when it reads it, and marks the issue resolved in the first
release that contains the commit, which needs the release's commits from
the section above (<https://docs.sentry.io/product/releases/associate-commits/>).

## Alerts

Each project has one alert, both made by Sentry when the project was
created and limited to the production environment on 2026-12-20:

| Workflow id | Project (issue stream detector) | Triggers | Action | Environment |
|---|---|---|---|---|
| 1613329 | `opencash-server` (2888050) | a new or an existing high-priority issue | e-mail to the issue owners, else the active members | `production` |
| 1613330 | `opencash-frontend` (2888052) | a new or an existing high-priority issue | e-mail to the issue owners, else the active members | `production` |

Alerts are workflows: `sentry api organizations/stichting-openhospi/workflows/<id>/`.
To rebuild one, PUT the object back with `"environment": "production"`.
The project option `sentry:feedback_user_report_notifications` of
`opencash-frontend` is on, so the team gets an e-mail for every report from
"Probleem melden".

## No GitHub issue from Sentry

Sentry opens no GitHub issue by itself, for an error or for a report. The
repository is public, and Sentry's "Create a GitHub issue" action writes a
body that cannot be limited to a title and a link: the action builds it
with `get_group_description`, which adds the event's stack trace and
exception text for an error, and the person's message for a report
(`src/sentry/rules/actions/integrations/create_ticket/utils.py` and
`src/sentry/integrations/github/issues.py` in `getsentry/sentry`). Open an
issue from a Sentry issue by hand, and copy only what may be public.

## Probleem melden

The user menu of the app opens Sentry's feedback form
(`resources/js/feedback.ts`) with these settings:

- No name and no e-mail field (`showName`, `showEmail` off), no Sentry
  branding, no button of its own (`autoInject` off).
- The report carries the user's id (`Sentry.setUser({ id })` in
  `AppLayout`), the tag `last_event_id` with the id of the last error the page
  sent, and the page's address without its query.
- While the form is open the page is masked (`resources/css/app.css`): only
  the navigation, the page title, column headers and buttons, marked
  `data-feedback-safe`, stay legible, so a screenshot shows nothing else. On
  a phone the form has no screenshot, and the text still goes.
