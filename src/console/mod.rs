// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

mod create_vereniging;
mod delete_departed;
mod index_sign_in;
mod keys;
mod liquidated;
mod verify_audit_chain;

use laravel::config::Section;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};

use crate::audit_anchors;
use crate::config::services::OpenBao;
use crate::encryption::renew_token;
use crate::mcp::tools::writes;
use crate::models::{
    CongressusMemberSync, CongressusSync, Declaratie, IssuerGrant, MollieTransaction, PasskeyReset, PontoRead,
    RecommandFetch, SignupContact, TakeoverRequest, decision, dormancy, notice, ponto_consent, restore_canary,
    retention,
};

// The app's and the admin's OpenBao tokens are periodic, 768 hours on the server: a daily renewal
// survives 31 missed days, and a refused one fails `schedule:run`, whose unit mails the team.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .call(async |bao: Section<OpenBao>| {
            renew_token(&bao.address, &bao.token).await?;
            renew_token(&bao.address, &bao.admin_token).await
        })
        .daily();
    schedule.call(PasskeyReset::expire_lapsed).hourly();
    // NOTE: owner decision of 2026-12-20: the restore test opens only this canary; a missing one is
    // made within the hour, before the nightly backup.
    schedule.call(restore_canary::ensure).name("restore-canary").hourly();
    // NOTE: OWASP ASVS 5.0 16.4.2 and 16.4.3: a removed or rewritten tail of an audit chain fails
    // this run within the hour of its last anchor; our own interval (#1410).
    schedule
        .call(audit_anchors::anchor_all)
        .name("audit-anchors")
        .hourly()
        .without_overlapping_for(60.minutes());
    // NOTE: ARCHITECTURE 4.4 ("Uitloggen en intrekken"): a revoked member loses access within 5 minutes.
    schedule
        .call(IssuerGrant::check_due)
        .name("issuer-grants-check")
        .every_minute()
        .without_overlapping_for(10.minutes());
    // NOTE: decision of 2026-12-18 on #61: the scheduled pull is the source of truth and a webhook
    // only starts it early; every 15 minutes keeps the daily proposal current. Our own interval.
    schedule
        .call(MollieTransaction::pull_all)
        .name("mollie-pull")
        .every_fifteen_minutes()
        .without_overlapping_for(30.minutes());
    // NOTE: verwerkersovereenkomst artikel 12: a breach notice reaches the bestuur within 24 hours;
    // a minute keeps the notice of the stichting's bestuur close to when it was written.
    schedule
        .call(notice::send_due)
        .name("admin-notices")
        .every_minute()
        .without_overlapping_for(10.minutes());
    // An approved takeover request gets its invitation within a minute of the decision; our own
    // interval (#557).
    schedule
        .call(TakeoverRequest::invite_approved)
        .name("takeover-invitations")
        .every_minute()
        .without_overlapping_for(10.minutes());
    // NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"): the notices and the dormancy follow the days.
    schedule
        .call(dormancy::run)
        .name("vereniging-dormancy")
        .daily()
        .without_overlapping_for(1.hours());
    // NOTE: verwerkersovereenkomst artikel 15 lid 8 and docs/ARCHITECTURE.md 4.3: the bestuur
    // hears of each decision of the team at once.
    schedule
        .call(decision::send_due)
        .name("decision-notices")
        .every_minute()
        .without_overlapping_for(10.minutes());
    schedule
        .call(decision::erase_rejection_reasons)
        .name("rejection-reasons")
        .daily();
    // NOTE: owner decision of 2026-12-21 (#1439): the applicant's contact goes 30 days after the decision.
    schedule
        .call(async || SignupContact::erase_decided().await.map(drop))
        .name("signup-contacts")
        .daily();
    // A failed mail keeps its addresses under the application key; the team retries it within a
    // week or it goes. No specification governs the week: our own design (#519).
    // NOTE: OWASP ASVS 5.0 14.2.7 and AVG art. 5 lid 1 onder e (storage limitation).
    schedule.command("queue:flush --hours=168").daily();
    // A grant lives 90 days at most; a write older than that cannot be retried (#1320).
    schedule
        .call(writes::prune)
        .name("mcp-writes-prune")
        .daily()
        .without_overlapping_for(1.hours());
    // NOTE: docs/ARCHITECTURE.md 4.11: each boekjaar goes when its retention ends, after the notices.
    schedule
        .call(retention::run)
        .name("boekjaar-retention")
        .daily()
        .without_overlapping_for(1.hours());
    // NOTE: docs/ARCHITECTURE.md 4.5: a rejected declaratie loses its receipt and IBAN 12 months on.
    schedule
        .call(Declaratie::clear_rejected)
        .name("declaraties-retention")
        .daily()
        .without_overlapping_for(1.hours());
    // NOTE: docs/ARCHITECTURE.md 4.4: the sale invoices of every vereniging with a Congressus key,
    // read once a night in its own slot from 01:00 to 06:00 Europe/Amsterdam (#697, #1054).
    schedule
        .call(CongressusSync::dispatch_due)
        .name("congressus-sync")
        .hourly()
        .without_overlapping_for(1.hours());
    // NOTE: decision on #995 (owner, 2026-12-19): the members sync daily and on the member webhooks;
    // #1054: each vereniging in its own night slot.
    schedule
        .call(CongressusMemberSync::dispatch_due)
        .name("congressus-member-sync")
        .hourly()
        .without_overlapping_for(1.hours());
    // NOTE: decision of 2026-12-19 on #181: one mail to the penningmeester 7 days before the bank's
    // consent ends.
    schedule
        .call(ponto_consent::notify_due)
        .name("ponto-consent")
        .daily_at("08:00")
        .without_overlapping_for(1.hours());
    // NOTE: Ponto Connect v2 services, "Fetching account information from Ponto": Ponto synchronizes
    // at 2, 8, 14 and 20 hours and advises reading an hour or two later; the scheduler runs in UTC.
    schedule
        .call(PontoRead::dispatch_all)
        .name("ponto-read")
        .cron("0 1,2,7,8,13,14,19,20 * * *")
        .when(async || -> laravel::Result<bool> {
            Ok(matches!(
                laravel::now().in_tz("Europe/Amsterdam")?.hour(),
                3 | 9 | 15 | 21
            ))
        })
        .without_overlapping_for(1.hours());
    // NOTE: decision of 2026-12-20 on #1155: a webhook starts the fetch at once, and a daily fetch of
    // the inbox catches every call that never came.
    schedule
        .call(RecommandFetch::dispatch_all)
        .name("recommand-fetch")
        .daily_at("05:30")
        .without_overlapping_for(1.hours());
}
