// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Recurring bookings (#604): booking forms the penningmeester repeats, which Te verwerken proposes
//! when they are due.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::{home, te_verwerken};
use crate::models::{BookingKind, RecurringBooking, RecurringBookingId, Template, User};

/// Lists the recurring bookings by their next date.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let templates = RecurringBooking::listed(&user).await?;
    let mut list = Vec::with_capacity(templates.len());
    for template in &templates {
        list.push(summary(template).await?);
    }

    Ok(inertia::render(
        "Boekingen/Terugkerend",
        props! { shell => home::shell(&user).await?, recurring => list },
    ))
}

/// Describes a recurring booking for a list: its form's kind, description and amount, how often,
/// its next and last date, and the IBAN its bank line comes from.
///
/// # Errors
///
/// Returns a key error when the form or the IBAN does not decrypt.
pub async fn summary(template: &RecurringBooking) -> laravel::Result<Value> {
    let draft = template.draft().await?;
    let cents = match draft.kind {
        BookingKind::Uit | BookingKind::In => template.cents.map(i64::abs),
        BookingKind::Overboeking => draft.cents,
        BookingKind::Memoriaal => draft
            .lines
            .iter()
            .try_fold(0_i64, |sum, line| sum.checked_add(line.debit.unwrap_or(0))),
    };

    Ok(json!({
        "id": template.id,
        "kind": draft.kind,
        "description": draft.description,
        "cents": cents,
        "interval": template.interval,
        "next": template.next_on,
        "ends": template.ends_on,
        "running": template.running(),
        "iban": template.decrypt_iban().await?.as_deref().map(te_verwerken::grouped),
    }))
}

/// Saves the booking form as a recurring booking, its date the first.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(template): Valid<Template>,
) -> laravel::Result<Redirect> {
    RecurringBooking::make(&user, template, "POST /boekingen/terugkerend").await?;

    Ok(redirect!(index))
}

/// Stops a recurring booking; what it booked stays.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<RecurringBookingId>,
) -> laravel::Result<Redirect> {
    RecurringBooking::of(&user, id)
        .await?
        .stop(&user, "DELETE /boekingen/terugkerend/{recurring}")
        .await?;

    Ok(redirect!(index))
}
