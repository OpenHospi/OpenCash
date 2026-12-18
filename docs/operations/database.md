<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# PostgreSQL: the connection budget

Each OpenCash process opens two connection pools to PostgreSQL:

| Pool | Variable | Default | What uses it |
|---|---|---|---|
| default | `DB_MAX_CONNECTIONS` | 10 (laravel-rust 0.4 `database.md`, "Defining more connections") | every query of a request, job or command |
| `cache` | `DB_CACHE_MAX_CONNECTIONS` | 4 (`src/config/database.rs`) | the database cache store, which holds the rate-limit counts apart from the request's transaction |

A pool opens connections as it needs them, up to its limit. The web server,
every `queue:work` process and every `schedule:run` started by cron are
processes of their own, and so is `laravel migrate` during a deploy. Each of
them can hold both pools in full.

Keep the sum under what PostgreSQL accepts from the `opencash` role:

```text
(web servers + queue workers + scheduler runs at once + 1 for migrate)
  × (DB_MAX_CONNECTIONS + DB_CACHE_MAX_CONNECTIONS)
  + the admin dashboard's own connections
  < max_connections − superuser_reserved_connections − reserved_connections
```

PostgreSQL's defaults are `max_connections` 100,
`superuser_reserved_connections` 3 and `reserved_connections` 0 (PostgreSQL
18 documentation, 19.3.1 "Connection Settings",
<https://www.postgresql.org/docs/18/runtime-config-connection.html>). With
the defaults above, one web server, two queue workers, one scheduler run
and a migration come to 5 × 14 = 70 connections, which leaves room for the
admin dashboard.

When you add a process or raise a pool, recompute the sum. A process that
cannot get a connection waits 30 seconds and then fails the request
(laravel-rust 0.4 `database.md`), so an exhausted budget shows as errors,
never as silently wrong data.

The tests use 4 connections per pool and at most 16 test threads
(`src/testing.rs`, `scripts/dev/with-scratch-services.sh`). Most tests use
the memory cache, so their cache pool never opens.

## An upload holds a connection, never a lock

Every signed-in request runs in one transaction (`scope_to_vereniging` in
`src/http/middleware/sign_in_scope.rs`), so it holds one connection of the
default pool from its first query to its response, and a refused upload
rolls back everything the request wrote. A form with an upload reads every
file before it writes anything: the entry, the document and the audit record
come after the read, so a slow file holds no lock on a boekjaar or on the
audit chain that another request waits on
(`a_slow_receipt_holds_no_lock_another_booking_waits_on` in
`tests/it/documents.rs`).

The read still holds its request's connection. It takes at most 10 seconds
per file, and the server reads two files at once (`src/models/document.rs`);
an upload that waits for its turn holds its connection as well. With the
default pool of 10, ten uploads at once take the whole pool, and a request
behind them waits up to the 30-second acquire timeout before it fails. A
PDF built to draw slowly takes the full 10 seconds; a receipt or an invoice
reads in well under a second. For the pilot's two or three verenigingen this
is accepted; when uploads at once come near the pool, raise
`DB_MAX_CONNECTIONS` and recompute the budget above.

## Who owns the schema

The app connects as `opencash`, which reads and writes rows and owns
nothing. `opencash_owner` owns the database, its tables, sequences and
functions, and runs every migration (`database/roles.sql`, #363). Only the
deploy step that migrates gets the owner's URL:

```sh
DB_MIGRATIONS_URL='postgres://opencash_owner:…@db/opencash?sslmode=verify-full' \
  ./opencash migrate --database migrations --force
```

The server that serves the app, its queue workers and its scheduler never
get `DB_MIGRATIONS_URL`; without it they have no `migrations` connection.
`migrate` without `--database migrations` runs as `opencash` and fails on the
first `CREATE`.

A new server, as a superuser, once: run `database/roles.sql`, then
`CREATE DATABASE opencash OWNER opencash_owner`. A server set up before #363,
once: run the `CREATE ROLE opencash_owner …` and `GRANT opencash TO
opencash_owner` lines of `database/roles.sql`, then
`ALTER DATABASE opencash OWNER TO opencash_owner`, and rebuild the schema with
`migrate:fresh --database migrations` (no release has shipped yet).
