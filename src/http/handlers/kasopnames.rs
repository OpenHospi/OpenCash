// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The kas (#1057): every role that reads the books sees each kas with its saldo and the counts,
//! and whoever books counts a kas and books the difference with a reason.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use opencash_money::Amount;
use serde_json::json;

use crate::models::Locale;
use crate::models::{
    Account, AccountId, Boekjaar, BoekjaarId, Count, JournalEntry, Kasopname, KasopnameError, LedgerPolicy,
    PostingError, User, today,
};

/// The difference to preview: the kas and the amount counted in cents.
#[laravel::query]
pub struct Preview {
    rekening: Option<AccountId>,
    geteld: Option<i64>,
}

/// Shows each kas with its saldo in the books today, the counts, and the difference of a count
/// being typed.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(preview): Query<Preview>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let on = today()?;
    let mut accounts = Vec::new();
    let mut names = HashMap::new();
    let mut difference = None;
    for kas in Kasopname::kassen(vereniging).await? {
        let (nl, en) = kas.names().await?;
        let name = if english { en } else { nl };
        let saldo = Kasopname::saldo_on(vereniging, kas.id, on).await?;
        if preview.rekening == Some(kas.id)
            && let Some(counted) = preview.geteld.filter(|cents| *cents >= 0)
        {
            difference = Some(Amount::new(counted)?.cents().checked_sub(saldo)?);
        }
        accounts.push(json!({ "id": kas.id, "number": kas.number, "name": name, "saldo": saldo }));
        names.insert(kas.id, name);
    }
    let boekjaren: HashMap<BoekjaarId, Boekjaar> = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .map(|boekjaar| (boekjaar.id, boekjaar))
        .collect();
    let mut counts = Vec::new();
    for count in Kasopname::history(vereniging).await? {
        if let Entry::Vacant(slot) = names.entry(count.account_id) {
            let (nl, en) = Account::find_or_fail(count.account_id).await?.names().await?;
            slot.insert(if english { en } else { nl });
        }
        let (entry, reason) = match count.journal_entry_id {
            Some(id) => {
                let entry = JournalEntry::query()
                    .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(id))
                    .first_or_fail()
                    .await?;
                let number = boekjaren
                    .get(&entry.boekjaar_id)
                    .or_abort(500)?
                    .entry_number(entry.number);
                (
                    Some(json!({ "id": id, "number": number })),
                    entry.decrypt_reason().await?,
                )
            }
            None => (None, None),
        };
        counts.push(json!({
            "id": count.id,
            "date": count.counted_on,
            "account": names.get(&count.account_id),
            "counted": count.counted,
            "difference": count.difference()?,
            "reason": reason,
            "entry": entry,
        }));
    }

    Ok(inertia::render(
        "Kas/Index",
        props! {
            "canBook" => user.can(LedgerPolicy::book, ()).await?,
            accounts,
            counts,
            difference,
        },
    ))
}

/// A count of a kas: the amount in cents and, with a difference, why.
#[laravel::input]
#[validate(authenticated)]
pub struct NewCount {
    #[validate(required.message("required"))]
    account: AccountId,
    #[validate(required.message("required"), min_value(0).message("kasCounted"))]
    counted: i64,
    reason: Option<String>,
}

/// Keeps a count of today and books its difference.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<NewCount>,
) -> laravel::Result<Redirect> {
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => "Cash count",
        Locale::Nl => "Kasopname",
    };
    let count = Count {
        account: input.account,
        counted: Amount::new(input.counted)?,
        reason: input.reason,
        description: description.to_owned(),
    };
    match Kasopname::keep(&user, "POST /boekingen/kas", count).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) => match (
            error.downcast_ref::<KasopnameError>(),
            error.downcast_ref::<PostingError>(),
        ) {
            (Some(KasopnameError::NotAKas), _) => invalid!(account => "kasAccount"),
            (Some(KasopnameError::NoReason), _) => invalid!(reason => "kasReason"),
            (Some(KasopnameError::AccountOff(account)), _) => invalid!(counted => format!("kasAccountOff|{account}")),
            (Some(KasopnameError::NoAccount), _) => invalid!(counted => "kasNoAccount"),
            (_, Some(PostingError::NoOpenBoekjaar(_))) => invalid!(counted => "assetNoOpenBoekjaar"),
            _ => Err(error),
        },
    }
}
