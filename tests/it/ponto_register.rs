// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A linked Ponto account that is a euro checking or savings account with an IBAN becomes a bank
//! account of the vereniging by itself, against a Ponto the HTTP fake plays with synthetic answers
//! shaped as the Ponto Connect v2 API reference's "List Accounts".

use app::models::{Account, AuditAction, AuditRecord, BankAccount, VerenigingId};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::bank_import::{iban, number, register};
use crate::ponto::{ACCOUNT, ORGANIZATION, OTHER_ORGANIZATION, account, accounts, connect, ponto, tokens, with_ponto};
use crate::verenigingen::vereniging;

const SCOPES: &str = "ai name offline_access";

/// Ponto's account `id` on IBAN `n` of `subtype` in `currency`.
fn listed(id: &str, n: u64, subtype: &str, currency: &str) -> Value {
    let mut listed = account(id, &iban(n));
    listed["attributes"]["subtype"] = json!(subtype);
    listed["attributes"]["currency"] = json!(currency);
    listed
}

fn id(n: u64) -> String {
    format!("00000000-0000-4000-8000-0000000ac{n:03}")
}

async fn registered(vereniging: VerenigingId) -> laravel::Result<Vec<BankAccount>> {
    vereniging.scope(async || BankAccount::of(vereniging).await).await
}

async fn from_ponto(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<usize> {
    vereniging
        .scope(async || AuditRecord::query().filter(AuditRecord::action.eq(action)).get().await)
        .await
        .map(|records| {
            records
                .iter()
                .filter(|record| record.source.as_deref() == Some("ponto"))
                .count()
        })
}

// NOTE: decision of 2026-12-19 on #181 (#982); Ponto Connect v2 API reference, "Account",
// `subtype`; RGS 3.9 BLimBanRba and BLimBanSpa.
#[laravel::test(app = with_ponto)]
async fn linking_registers_each_euro_checking_and_savings_account_by_itself(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = ponto(
            tokens(SCOPES),
            ORGANIZATION,
            vec![
                listed(&id(1), 1, "checking", "EUR"),
                listed(&id(2), 2, "savings", "EUR"),
                listed(&id(3), 3, "checking", "EUR"),
                listed(&id(4), 4, "card", "EUR"),
                listed(&id(5), 5, "checking", "USD"),
            ],
        );
        connect(&app, a, &pen).await.assert_redirect();
    }

    let banks = registered(a).await?;
    assert_eq!(banks.len(), 3);
    let bank = number(a, "1100").await?;
    let savings = number(a, "1110").await?;
    let added = a
        .scope(async || {
            Account::query()
                .filter(Account::number.eq("1121"))
                .first_or_fail()
                .await
        })
        .await?;
    assert_eq!(added.rgs_code, "BLimBanRba");
    assert!(added.enabled);
    let ledgers: Vec<_> = banks.iter().map(|bank| bank.account_id).collect();
    assert_eq!(ledgers, [bank, savings, added.id]);
    assert!(banks.iter().all(|bank| bank.declared_by == pen.id));
    assert_eq!(from_ponto(a, AuditAction::BankAccountRegistered).await?, 3);
    assert_eq!(from_ponto(a, AuditAction::AccountAdded).await?, 1);
    let linked = accounts(a).await?;
    assert_eq!(
        linked
            .iter()
            .map(|account| account.bank_account_id.is_some())
            .collect::<Vec<_>>(),
        [true, true, true, false, false]
    );
    assert!(linked[..3].iter().all(|account| account.starts_on.is_some()));

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn a_registered_iban_keeps_its_bank_account_and_another_vereniging_registers_its_own(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen_a) = vereniging(&app, "A").await?;
    register(&app, a, &pen_a, 1).await.assert_redirect();
    let before = registered(a).await?;
    {
        let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![account(ACCOUNT, &iban(1))]);
        connect(&app, a, &pen_a).await.assert_redirect();
    }
    let after = registered(a).await?;
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].id, before[0].id);
    assert_eq!(accounts(a).await?[0].bank_account_id, Some(before[0].id));
    assert_eq!(from_ponto(a, AuditAction::BankAccountRegistered).await?, 0);

    let (b, pen_b) = vereniging(&app, "B").await?;
    {
        let _http = ponto(
            tokens(SCOPES),
            OTHER_ORGANIZATION,
            vec![account("00000000-0000-4000-8000-0000000acc0b", &iban(1))],
        );
        connect(&app, b, &pen_b).await.assert_redirect();
    }
    let theirs = registered(b).await?;
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0].account_id, number(b, "1100").await?);
    assert_eq!(registered(a).await?.len(), 1);

    Ok(())
}
