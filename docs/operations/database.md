<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# PostgreSQL: the connection budget

Each OpenCash process can open these pools (`src/config/database.rs`):

| Pool | Database user | Size | Opened by |
|---|---|---|---|
| default | `opencash` | `DB_MAX_CONNECTIONS`, 10 by default (laravel-rust 0.4 `database.md`, "Defining more connections") | every query of a request, job or command |
| `cache` | `opencash` | `DB_CACHE_MAX_CONNECTIONS`, 4 by default | the database cache store, which keeps rate-limit counts apart from the request's transaction |
| `admin` | `opencash_admin` (`DB_ADMIN_URL`) | 2 | requests of the admin dashboard |
| `rekey` | `opencash_rekey` (`DB_REKEY_URL`) | 1 | the queued job that re-encrypts under a new data key |
| `migrations` | `opencash_owner` (`DB_MIGRATIONS_URL`) | as the default pool | `migrate --database migrations`, only where that URL is set |

A pool opens connections as it needs them, up to its size. On the server
the processes are `opencash-web` (the admin dashboard included),
`opencash-queue`, `opencash-congressus`, `opencash-schedule` (each
minute), `key-deletion` (once a day) and the deploy's `migrate`. With the
defaults that is at most:

| Process | Pools | Connections |
|---|---|---|
| `opencash-web` | default, cache, admin | 16 |
| `opencash-queue` | default, cache, rekey | 15 |
| `opencash-congressus` | default, cache | 14 |
| `opencash-schedule` | default, cache | 14 |
| `key-deletion` | default, cache | 14 |
| deploy `migrate` | migrations | 10 |
| | | 83 |

Keep the sum under
`max_connections − superuser_reserved_connections − reserved_connections`.
PostgreSQL's defaults, which the server keeps, are 100, 3 and 0 (PostgreSQL
18 documentation, 19.3.1 "Connection Settings",
<https://www.postgresql.org/docs/18/runtime-config-connection.html>), so
97 connections are available.

When you add a process or raise a pool, recompute the sum. A process that
cannot get a connection waits 30 seconds and then fails (laravel-rust 0.4
`database.md`), so an exhausted budget shows as errors, never as wrong data.

The tests set `DB_MAX_CONNECTIONS` to 4 (`src/testing.rs`) and run 6
threads (`RUST_TEST_THREADS` in `scripts/dev/with-scratch-services.sh`).
Most tests use the memory cache, so their cache pool never opens.

## An upload holds no connection and no lock

Every signed-in request runs in one transaction (`scope_to_vereniging` in
`src/http/middleware/sign_in_scope.rs`), so it holds one connection of the
default pool from its first query to its response, and a refused upload
rolls back everything the request wrote. A form's uploads are read before
that: `read_uploads` (`src/http/middleware/upload_reading.rs`) runs in the
web group before `scope_to_vereniging`, reads every file of a signed-in
form, and the handler gets the result. A read takes at most 10 seconds per
file, two files at once (`src/models/document.rs`), and holds neither a
connection nor a lock on a boekjaar or the audit chain
(`a_slow_receipt_holds_no_lock_another_booking_waits_on` in
`tests/it/documents.rs` runs on a pool of one connection).

## Who owns the schema

The app connects as `opencash`, which reads and writes rows and owns
nothing; its connections refuse a user that may change the schema or
bypasses row-level security. `opencash_owner` owns the database, its
tables, sequences and functions, and runs every migration
(`database/roles.sql`, #363). Only the deploy step that migrates gets the
owner's URL:

```sh
DB_MIGRATIONS_URL='postgres://opencash_owner:…@db/opencash?sslmode=verify-full' \
  ./opencash migrate --database migrations --force
```

On the server that URL lives in `/etc/opencash/migrate.env`, which only
`opencash-deploy` reads (`opencash-first-boot`). The web server, the queue
workers and the scheduler never get it, so they have no `migrations`
connection. `migrate` without `--database migrations` runs as `opencash`
and fails on the first `CREATE`. Locally, in `APP_ENV=local` or `testing`,
an empty `DB_MIGRATIONS_URL`, `DB_ADMIN_URL` or `DB_REKEY_URL` means
`DATABASE_URL` with that pool's user and no password.

A new server, as a superuser, once: run `database/roles.sql`, then
`CREATE DATABASE opencash OWNER opencash_owner`. `opencash-first-boot` does
both on the production server.
