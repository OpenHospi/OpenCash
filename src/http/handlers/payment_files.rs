// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Uitbetalen: the approved declaraties the penningmeester pays, and the SEPA payment files
//! (pain.001) made of them (docs/ARCHITECTURE.md 4.5 "Uitbetalen").

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::declaraties::DECLARATIES;
use crate::http::handlers::language::Locale;
use crate::http::handlers::{home, te_verwerken};
use crate::models::{
    Account, BankAccount, Declaratie, DeclaratieStatus, LedgerPolicy, PaymentFile, PaymentFileId, PaymentOrder, User,
    Vereniging,
};

/// Where a payment file is downloaded.
const PAYMENT_FILES: &str = "/declaraties/betaalbestanden";

/// Lists every approved declaratie that waits for payment, with the file that holds it, and the
/// bank accounts to pay from.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::configure, ()).await?;
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let files: HashMap<_, _> = PaymentFile::holding(vereniging)
        .await?
        .into_iter()
        .map(|line| (line.declaratie_id, line.payment_file_id))
        .collect();
    let approved = Declaratie::query()
        .filter(Declaratie::vereniging_id.eq(vereniging) & Declaratie::status.eq(DeclaratieStatus::Goedgekeurd))
        .order_by(Declaratie::spent_on)
        .order_by(Declaratie::id)
        .get()
        .await?;
    let mut names = HashMap::new();
    let mut declaraties = Vec::with_capacity(approved.len());
    for declaratie in approved {
        if let Entry::Vacant(slot) = names.entry(declaratie.submitted_by) {
            let submitter = User::query()
                .filter(User::vereniging_id.eq(vereniging) & User::id.eq(declaratie.submitted_by))
                .first_or_fail()
                .await?;
            slot.insert(submitter.person().await?.name);
        }
        let file = files.get(&declaratie.id);
        declaraties.push(json!({
            "id": declaratie.id,
            "href": format!("{DECLARATIES}/{}", declaratie.id),
            "date": declaratie.spent_on,
            "person": names.get(&declaratie.submitted_by),
            "description": declaratie.decrypt_description().await?,
            "cents": declaratie.cents,
            "iban": declaratie.payee().await?.map(|payee| te_verwerken::grouped(&payee.iban)),
            "file": file.map(|file| json!({ "id": file, "href": format!("{PAYMENT_FILES}/{file}") })),
        }));
    }
    let mut banks = Vec::new();
    for bank in BankAccount::of(vereniging).await? {
        let account = Account::query()
            .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(bank.account_id))
            .first_or_fail()
            .await?;
        let (name, name_en) = account.names().await?;
        banks.push(json!({
            "value": bank.id.to_string(),
            "name": if english { name_en } else { name },
            "iban": te_verwerken::grouped(&bank.decrypt_iban().await?),
        }));
    }

    Ok(inertia::render(
        "Declaraties/Uitbetalen",
        props! {
            shell => home::shell(&user).await?,
            payout => Vereniging::find_or_fail(vereniging).await?.declaratie_payout,
            banks,
            declaraties,
        },
    ))
}

/// Makes a payment file of the chosen declaraties and comes back with its download, which the page
/// starts.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(order): Valid<PaymentOrder>,
) -> laravel::Result<Redirect> {
    let file = PaymentFile::make(&user, "POST /declaraties/betaalbestanden", order).await?;
    inertia::flash("download", format!("{PAYMENT_FILES}/{}", file.id))?;

    Ok(redirect!(index))
}

/// Sends the pain.001 file to upload at the bank.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<PaymentFileId>,
) -> laravel::Result<Download> {
    let (name, xml) = PaymentFile::download(&user, "GET /declaraties/betaalbestanden/{file}", id).await?;

    Ok(Download::new(name, xml))
}
