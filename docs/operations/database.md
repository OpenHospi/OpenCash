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
