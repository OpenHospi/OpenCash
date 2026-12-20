// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Corrigeren: the reversal and the corrected entry, posted together with a reason
//! (docs/ARCHITECTURE.md 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::json;

use crate::http::handlers::journal_entries::{self, Start};
use crate::models::{
    Boekjaar, Booking, BookingKind, BookingLine, Categories, JournalEntry, JournalEntryId, LedgerPolicy, User,
};

/// The corrected entry as a memoriaal, with the reason for the correction.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct Correction {
    #[validate(required.message("reason"), max_length(500).message("descriptionLength"))]
    reason: String,
    #[validate(required.message("required"), invalid = "date")]
    #[schemars(with = "String", extend("format" = "date"))]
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
    let draft = entry.draft(entry.booked_on).await?;
    let correction = json!({ "id": entry.id, "number": boekjaar.entry_number(entry.number), "form": draft });

    journal_entries::form(
        &user,
        &request,
        Start {
            correction,
            ..Start::default()
        },
    )
    .await
}

/// Posts the reversal of the entry and the corrected entry in one transaction.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<JournalEntryId>,
    Valid(correction): Valid<Correction>,
) -> laravel::Result<Redirect> {
    let corrected = correct(&user, id, correction, "POST /boekingen/correctie").await?;

    Ok(redirect!(journal_entries::show, corrected.id))
}

/// Corrects entry `id` as `user` with a reversal and the corrected entry, and returns the latter.
///
/// # Errors
///
/// Returns a `403` when `user` may not book, a `404` for an entry of another vereniging, and the
/// errors of [`JournalEntry::correct`].
pub async fn correct(
    user: &User,
    id: JournalEntryId,
    correction: Correction,
    source: &str,
) -> laravel::Result<JournalEntry> {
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
        recurring: None,
        reason: None,
        document: None,
        files: None,
    };
    let entry = booking.entry(user.vereniging_id, Categories::OfKind).await?;
    let (_, corrected) = JournalEntry::correct(user, source, id, entry, &correction.reason).await?;

    Ok(corrected)
}
