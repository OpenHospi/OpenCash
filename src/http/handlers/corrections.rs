// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Corrigeren: the reversal and the corrected entry, posted together with a reason
//! (docs/ARCHITECTURE.md 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;
use serde_json::{Value, json};

use crate::http::handlers::journal_entries;
use crate::models::{
    Boekjaar, Booking, BookingKind, BookingLine, Categories, Draft, DraftLine, JournalEntry, JournalEntryId,
    JournalLine, LedgerPolicy, PostingError, User,
};

/// The corrected entry as a memoriaal, with the reason for the correction.
#[laravel::input]
#[validate(authenticated)]
pub struct Correction {
    #[validate(required.message("reason"), max_length(500).message("descriptionLength"))]
    reason: String,
    #[validate(required.message("required"), invalid = "date")]
    date: Date,
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    description: String,
    #[validate(max_items(100).message("tooManyLines"))]
    #[serde(default)]
    lines: Vec<BookingLine>,
}

/// Shows the booking form filled in with the entry's lines, to correct them.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<JournalEntryId>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::book, ()).await?;
    let vereniging = user.vereniging_id;
    let entry = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(id))
        .first_or_fail()
        .await?;
    let boekjaar = Boekjaar::find_or_fail(entry.boekjaar_id).await?;
    let lines = JournalLine::query()
        .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(id))
        .order_by(JournalLine::id)
        .get()
        .await?
        .into_iter()
        .map(|line| {
            let cents = Cents::new(line.amount).map_err(PostingError::from)?;
            Ok(DraftLine {
                account: Some(line.account_id),
                kostenplaats: line.kostenplaats_id,
                subkostenplaats: line.subkostenplaats_id,
                cents: None,
                debit: (cents.get() > 0).then_some(cents.get()),
                credit: (cents.get() < 0).then(|| cents.magnitude().get()),
                btw: None,
                btw_cents: None,
                rubriek: line.btw_code,
                rgs_mutatie: line.rgs_mutatie,
            })
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    let draft = Draft {
        kind: BookingKind::Memoriaal,
        date: Some(entry.booked_on),
        description: Some(entry.decrypt_description().await?),
        from: None,
        to: None,
        cents: None,
        lines,
        reason: None,
    };
    let correction = json!({ "id": entry.id, "number": boekjaar.entry_number(entry.number), "form": draft });

    journal_entries::form(&user, &request, Value::Null, correction, Value::Null).await
}

/// Posts the reversal of the entry and the corrected entry in one transaction.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<JournalEntryId>,
    Valid(correction): Valid<Correction>,
) -> laravel::Result<Redirect> {
    user.authorize(LedgerPolicy::book, ()).await?;
    // Another vereniging's entry does not exist here, whatever the form holds.
    JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(user.vereniging_id) & JournalEntry::id.eq(id))
        .exists()
        .await?
        .then_some(())
        .or_abort(404)?;
    let booking = Booking {
        kind: BookingKind::Memoriaal,
        date: correction.date,
        description: correction.description,
        from: None,
        to: None,
        cents: None,
        lines: correction.lines,
        concept: None,
        reason: None,
        document: None,
        files: None,
    };
    let entry = booking.entry(user.vereniging_id, Categories::OfKind).await?;
    let (_, corrected) =
        JournalEntry::correct(&user, "POST /boekingen/correctie", id, entry, &correction.reason).await?;

    Ok(redirect!(journal_entries::show, corrected.id))
}
