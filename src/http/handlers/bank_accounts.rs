// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Bankrekeningen: the vereniging's bank accounts, each on a bank account of
//! the ledger (docs/ARCHITECTURE.md 5).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{journal_entries, te_verwerken};
use crate::models::Locale;
use crate::models::{
    Account, AccountId, BankAccount, BankAccountId, BankStatement, Kostenplaats, KostenplaatsId, LedgerPolicy, PONTO,
    PontoAccount, PontoConsent, Registration, RolePolicy, User, today,
};

/// The kostenplaats a bank account belongs to, or none.
#[laravel::input]
#[validate(authenticated)]
pub struct KostenplaatsChoice {
    kostenplaats: Option<KostenplaatsId>,
}

/// Lists the bank accounts with their ledger account, kostenplaats and last statement.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let ledger: HashMap<AccountId, Account> = Account::query()
        .filter(Account::vereniging_id.eq(vereniging))
        .get()
        .await?
        .into_iter()
        .map(|account| (account.id, account))
        .collect();
    let mut places = HashMap::new();
    for place in Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging))
        .get()
        .await?
    {
        let item = json!({
            "value": place.id.to_string(),
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
        });
        places.insert(place.id, item);
    }
    let banks = BankAccount::of(vereniging).await?;
    // The bank accounts Ponto read lines of.
    let ponto_read = db::query!(
        "SELECT DISTINCT bank_account_id FROM bank_statements WHERE vereniging_id = {vereniging} AND source = {PONTO}"
    )
    .select_as::<BankAccountId>()
    .await?;
    let mut accounts = Vec::with_capacity(banks.len());
    for bank in &banks {
        let account = ledger.get(&bank.account_id).or_abort(500)?;
        let (name, name_en) = account.names().await?;
        let statement = BankStatement::query()
            .filter(BankStatement::vereniging_id.eq(vereniging) & BankStatement::bank_account_id.eq(bank.id))
            .order_by(BankStatement::closing_on.desc())
            .first()
            .await?;
        // NOTE: Ponto Connect v2 API reference, "Account", `deprecated`: the bank no longer serves an
        // account through Ponto; an account Ponto stopped listing is gone from the integration too.
        let ponto = match PontoAccount::query()
            .filter(PontoAccount::vereniging_id.eq(vereniging) & PontoAccount::bank_account_id.eq(bank.id))
            .first()
            .await?
        {
            Some(read) if !read.deprecated => Some("linked"),
            Some(_) => Some("gone"),
            None => ponto_read.contains(&bank.id).then_some("gone"),
        };
        let iban = bank.decrypt_iban().await?;
        accounts.push(json!({
            "id": bank.id,
            "name": if english { name_en } else { name },
            "ponto": ponto,
            "bankCode": te_verwerken::bank_code(&iban),
            "iban": te_verwerken::grouped(&iban),
            "ledger": account.number,
            "kostenplaats": account.kostenplaats_id.and_then(|id| places.get(&id)),
            "statement": statement.map(|statement| statement.closing_on),
        }));
    }
    let registered: Vec<AccountId> = banks.iter().map(|bank| bank.account_id).collect();
    let choices: Vec<_> = Account::bookable(vereniging, today()?)
        .await?
        .into_iter()
        .filter(|account| account.rgs_code.starts_with("BLimBan") && !registered.contains(&account.id))
        .map(|account| {
            json!({
                "value": account.id.to_string(),
                "number": account.number,
                "name": if english { account.name_en } else { account.name },
            })
        })
        .collect();

    Ok(inertia::render(
        "Settings/Bankrekeningen",
        props! {
            accounts,
            ledgerAccounts => choices,
            kostenplaatsen => journal_entries::kostenplaatsen(vereniging).await?,
            canEdit => user.can(LedgerPolicy::configure, ()).await?,
            pontoConsent => PontoConsent::banner(&user).await?,
        },
    ))
}

/// Registers a bank account the penningmeester declares the vereniging's own.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Registration>,
) -> laravel::Result<Redirect> {
    BankAccount::register(&user, form).await?;

    Ok(redirect!(index))
}

/// Moves a bank account to another kostenplaats, or unlinks it.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<BankAccountId>,
    Valid(choice): Valid<KostenplaatsChoice>,
) -> laravel::Result<Redirect> {
    BankAccount::query()
        .filter(BankAccount::vereniging_id.eq(user.vereniging_id) & BankAccount::id.eq(id))
        .first_or_fail()
        .await?
        .set_kostenplaats(&user, choice.kostenplaats)
        .await?;

    Ok(redirect!(index))
}
