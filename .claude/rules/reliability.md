<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Reliability and financial correctness

A penningmeester signs the annual accounts and a board answers to its
members and the Belastingdienst from what OpenCash shows. A wrong total, a
lost booking or a booking counted twice does real harm; a loud failure does
not. Each rule names what enforces it, and a rule without a failing check is
a wish, so a new rule comes with its check.

## Enforcement tiers (strongest first)

1. **Type property:** the type system makes the violation unrepresentable.
2. **Database constraint:** a `CHECK`, a foreign key, a unique index, a
   trigger that refuses the write.
3. **A test or a CI job.**
4. **Review-enforced** (keep it small), marked below.

## Money

- **Money is never a float.** An amount is an integer number of euro cents
  (`i64`) in a newtype, or an exact decimal where a rule needs more places;
  in PostgreSQL a `bigint` of cents or a `numeric` with a fixed scale. On the
  wire and in props it is an integer or a decimal string, never a JSON
  float. (Tier 1 and 2.)
- **Rounding is explicit.** Every division (a VAT share, a split over
  kostenplaatsen) names its rounding mode and where the remainder goes, as the
  governing rule states it; the parts always sum to the whole. (Tier 3.)
- **Currency is EUR.** A foreign-currency amount, if it ever enters through
  an integration, is converted at a recorded rate with its source; never
  mixed into a euro sum. (Tier 1.)

## Double entry

- **Every journal entry balances:** the sum of its debits equals the sum of
  its credits, checked in the domain type and again by the database before
  commit. An unbalanced entry is refused whole. (Tier 1, 2 and 3.)
- **Posted entries are immutable.** A posted entry is never updated or
  deleted; a correction is a reversing or correcting entry that references
  the original. A closed financial year takes no new entries. (Tier 2 and 3.)
- **Every entry is complete:** date, financial year, accounts, amounts,
  description, the source document or event it came from, the kostenplaats
  (cost centre) where the chart of accounts requires one, and who posted it.
  (Tier 1 and 2.)
- **Sequences have no gaps where the law needs them** (invoice numbers);
  a number is assigned in the same transaction that posts. (Tier 2 and 3.)

## Audit trail and retention

- **Every change to financial data leaves an audit record:** who, when,
  what, from which request or job, in the same transaction as the change.
  The audit log is append-only and its records are hash-chained, and the
  head of every chain is anchored hourly in OpenBao, where the app can add
  an anchor and never change or remove one. A removed or altered record
  from before the last anchor is detectable. (Tier 2 and 3.)
- **Retention follows OpenCash's schedule.** The bewaarplicht (BW 2:10
  lid 3, AWR art. 52 lid 4; for onroerende zaken of a btw-ondernemer Wet
  OB 1968 art. 34a) rests on the vereniging;
  OpenCash keeps each boekjaar and each document until its retention date
  (`docs/ARCHITECTURE.md` 4.11), so an active vereniging meets the duty in
  OpenCash. A user can never delete posted bookkeeping or its source
  documents. Only two paths remove them: the retention schedule after its
  notices, and the exit or rejection flow, which gives the full export
  first and has the bestuur confirm that the vereniging carries the
  bewaarplicht itself. The exit deletion runs on schedule once the
  read-only days passed, never while a preservation order runs and at most
  three keys a day (`docs/ARCHITECTURE.md` 4.11 and 4.14). Personal data is minimised under the AVG. The exact
  periods and their start come from the vendored texts, cited. (Tier 3.)
- **The audit chain holds ids, not personal data.** A chained or signed
  audit record names the user, the tenant and the row by id, so personal
  data (an applicant's name and e-mail, an IBAN) can be erased when its
  retention ends (AVG art. 5 lid 1 onder e, art. 17) without breaking the
  chain. (Tier 3.)

## Integrations and background work

- **Webhooks and imports are idempotent.** A Mollie webhook, a bank
  transaction import or a Congressus sync carries a provider id; processing
  the same id twice books once (a unique constraint on the provider id per
  tenant). A webhook body is never trusted: the payment is fetched from the
  provider's API before anything is booked. (Tier 2 and 3.)
- **Queued jobs are safe to retry:** a job that fails half-way leaves no
  partial booking (one transaction per unit of work) and can run again.
  (Tier 3.)
- **Every external call has a timeout** and a clear failure state the user
  sees ("Mollie is niet bereikbaar"); an outage never shows as an empty
  list or a zero balance. (Review-enforced.)

## Fail loud, never guess

- A missing configuration value (a key reference, a database URL, an OIDC
  setting) stops the server at startup. A value that fails parsing is an
  error, never a default. (Tier 3.)
- Validate at every trust boundary with typed input (`Valid<T>`,
  `Query<T>`, a typed webhook payload); inside the boundary, trust the
  types. (Tier 1.)
- No silent catch: an error is propagated with its cause, or handled with a
  `// NOTE:` that says why continuing is correct. (Review-enforced.)

## Observability

- Errors and traces go to Sentry, organisation `stichting-openhospi`, in
  the EU region (`de.sentry.io`), over the OpenTelemetry exporter the
  framework provides (`.env.example`); the DSN and keys come from the
  environment.
- **Never send ledger data, an amount tied to a person, or personal data**
  to Sentry or any telemetry: no request or response body, no journal
  line, no IBAN, no name or e-mail address, no token. Logs and events carry
  ids (request, tenant, user, entry) and status codes. Scrub before send,
  and test that a sample error event holds none of these. (Tier 3.)

## Dependencies

Pinned and vetted: `Cargo.lock` and `package-lock.json` committed and installed
with `npm ci`, npm versions exact or a caret range, a version checked live when added, cargo-deny in CI
(`ci-cd.md`). (Tier 2 and 3.)
