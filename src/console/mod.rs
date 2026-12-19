// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

mod create_vereniging;
mod index_sign_in;
mod keys;
mod liquidated;
mod verify_audit_chain;

use laravel::config::Section;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};

use crate::config::services::OpenBao;
use crate::encryption::renew_token;
use crate::models::{
    CongressusSync, Declaratie, IssuerGrant, MollieTransaction, PasskeyReset, TakeoverRequest, Vereniging, dormancy,
    notice, retention, suspension,
};

// The app's OpenBao token is periodic, 768 hours on the server: a daily renewal survives 31 missed
// days, and a refused one fails `schedule:run`, whose unit mails the team.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .call(async |bao: Section<OpenBao>| renew_token(&bao).await)
        .daily();
    schedule.call(PasskeyReset::expire_lapsed).hourly();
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
    // NOTE: verwerkersovereenkomst artikel 15 lid 8: the bestuur hears of a suspension and its lift
    // at once.
    schedule
        .call(suspension::send_due)
        .name("suspension-notices")
        .every_minute()
        .without_overlapping_for(10.minutes());
    // A failed mail keeps its addresses under the application key; the team retries it within a
    // week or it goes. No specification governs the week: our own design (#519).
    // NOTE: OWASP ASVS 5.0 14.2.7 and AVG art. 5 lid 1 onder e (storage limitation).
    schedule.command("queue:flush --hours=168").daily();
    // NOTE: docs/ARCHITECTURE.md 4.11: each boekjaar goes when its retention ends, after the notices.
    schedule
        .call(retention::run)
        .name("boekjaar-retention")
        .daily()
        .without_overlapping_for(1.hours());
    // NOTE: decision 4 on #759: a vereniging that left goes once its read-only days passed, unless a
    // hold runs; a capped run fails, so its unit mails the team.
    schedule
        .call(Vereniging::delete_departed)
        .name("vereniging-exit-deletion")
        .daily()
        .without_overlapping_for(1.hours());
    // NOTE: docs/ARCHITECTURE.md 4.5: a rejected declaratie loses its receipt and IBAN 12 months on.
    schedule
        .call(Declaratie::clear_rejected)
        .name("declaraties-retention")
        .daily()
        .without_overlapping_for(1.hours());
    // NOTE: docs/ARCHITECTURE.md 4.4: the sale invoices of every vereniging with a Congressus key,
    // read once a day (#697).
    schedule
        .call(CongressusSync::dispatch_all)
        .name("congressus-sync")
        .daily()
        .without_overlapping_for(1.hours());
}
