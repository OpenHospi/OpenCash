// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The beginbalans of the vereniging's first boekjaar: entered once by the penningmeester as one
//! opening entry, read by every role (docs/ARCHITECTURE.md 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use opencash_money::{Cents, Side};
use serde_json::{Value, json};

use crate::http::handlers::journal_entries;
use crate::models::Locale;
use crate::models::beginbalans::{self, Beginbalans};

use crate::models::xaf_switch::{self, CodeKind};
use crate::models::{
    Account, Asset, BoekjaarState, BtwPlicht, BtwStatus, Document, JournalEntry, JournalLine, LedgerPolicy, User,
    XafSwitch,
};

/// Shows the beginbalans: the form while the first boekjaar has none, the mapping of a switch while
/// it waits, its saldi once posted.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaar = beginbalans::first_boekjaar(user.vereniging_id).await?;
    let entry = beginbalans::opening_entry(&boekjaar).await?;
    let english = matches!(Locale::of(&request), Locale::En);
    let mut documents = Vec::new();
    if let Some(entry) = &entry {
        for document in Document::of_entry(entry).await? {
            documents.push(document.shown().await?);
        }
    }
    let mut asset_lines = Vec::new();
    if let Some(entry) = &entry {
        let vereniging = user.vereniging_id;
        for line in JournalLine::query()
            .filter(JournalLine::vereniging_id.eq(vereniging) & JournalLine::journal_entry_id.eq(entry.id))
            .filter(JournalLine::amount.gt(Cents::ZERO))
            .order_by(JournalLine::id)
            .get()
            .await?
        {
            let account = Account::query()
                .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(line.account_id))
                .first_or_fail()
                .await?;
            if !Asset::on_asset_account(&account.rgs_code) {
                continue;
            }
            let assets = Asset::query()
                .filter(Asset::vereniging_id.eq(vereniging) & Asset::journal_line_id.eq(line.id))
                .count()
                .await?;
            let (name, name_en) = account.names().await?;
            let (plichtig, btw) = Asset::btw_of_line(vereniging, line.id).await?;
            asset_lines.push(json!({
                "line": line.id,
                "plichtig": plichtig,
                "btw": btw,
                "account": format!("{} {}", account.number, if english { name_en } else { name }),
                "date": entry.booked_on,
                "cost": line.amount,
                "assets": assets,
            }));
        }
    }
    let can_add_document = entry.is_some() && user.can(LedgerPolicy::configure, ()).await?;
    let can_enter =
        entry.is_none() && boekjaar.state == BoekjaarState::Open && user.can(LedgerPolicy::configure, ()).await?;
    let can_import_xaf = can_enter && xaf_switch::startable(user.vereniging_id).await?.is_some();
    let xaf = match XafSwitch::of(user.vereniging_id).await? {
        Some(switch) if switch.journal_entry_id.is_some() => json!({
            "switchedOn": switch.switched_on,
            "files": files(&switch).await?,
        }),
        Some(switch) if can_enter => {
            let mappings = switch.mappings().await?;
            let result = mappings
                .iter()
                .filter(|row| !row.balans)
                .try_fold(Cents::ZERO, |sum, row| sum.checked_add(row.opening))?;
            let codes = switch.proposals().await?;
            let vereniging = user.vereniging_id;
            let btw_plichtig = BtwStatus::query()
                .filter(BtwStatus::vereniging_id.eq(vereniging) & BtwStatus::status.eq(BtwPlicht::BtwPlichtig))
                .exists()
                .await?;
            let accounts: Vec<Value> = Account::chart(vereniging, boekjaar.starts_on)
                .await?
                .into_iter()
                .map(|account| {
                    json!({
                        "value": account.id.to_string(),
                        "number": account.number,
                        "name": if english { account.name_en } else { account.name },
                        "balans": account.rgs_code.starts_with('B'),
                    })
                })
                .collect();
            json!({
                "switchedOn": switch.switched_on,
                "files": files(&switch).await?,
                "result": result.negated(),
                "rows": mappings,
                "noVatCodes": btw_plichtig && !codes.iter().any(|code| code.kind == CodeKind::Vat),
                "codes": codes,
                "filed": switch.filed_tijdvakken().await?,
                "accounts": accounts,
                "rgsCodes": Account::rgs_codes().await?,
                "kostenplaatsen": journal_entries::kostenplaatsen(vereniging).await?,
                "subkostenplaatsen": journal_entries::subkostenplaatsen(vereniging).await?,
            })
        }
        _ => Value::Null,
    };
    let rows = if entry.is_none() && !can_enter {
        Vec::new()
    } else {
        beginbalans::saldi(&boekjaar, entry.as_ref()).await?
    };
    // The posted opening entry balances, so its debit total is its credit total.
    let total = match &entry {
        Some(_) => Some(
            rows.iter()
                .map(|saldo| {
                    if saldo.side == Side::Credit {
                        saldo.cents.negated()
                    } else {
                        saldo.cents
                    }
                })
                .filter(|signed| *signed > Cents::ZERO)
                .try_fold(Cents::ZERO, Cents::checked_add)?,
        ),
        None => None,
    };
    let saldi: Vec<Value> = rows
        .into_iter()
        .map(|saldo| {
            json!({
                "account": saldo.account,
                "number": saldo.number,
                "name": if english { saldo.name_en } else { saldo.name },
                "kind": saldo.kind,
                "credit": saldo.side == Side::Credit,
                "cents": saldo.cents,
            })
        })
        .collect();

    Ok(inertia::render(
        "Beginbalans/Show",
        props! {
            boekjaar => json!({ "id": boekjaar.id, "label": boekjaar.label(), "date": boekjaar.starts_on }),
            entry => entry.map(|entry: JournalEntry| json!({ "id": entry.id, "number": boekjaar.entry_number(entry.number) })),
            canEnter => can_enter,
            canImportXaf => can_import_xaf,
            xaf,
            canAddDocument => can_add_document,
            documents,
            saldi,
            total,
            assetLines => asset_lines,
            kostenplaatsen => if can_add_document { journal_entries::kostenplaatsen(user.vereniging_id).await? } else { Vec::new() },
            assetLife => Asset::settings(user.vereniging_id).await?.afschrijvingstermijn,
        },
    ))
}

/// Posts the beginbalans as the opening entry of the first boekjaar, dated its first day.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Beginbalans>,
) -> laravel::Result<Redirect> {
    user.authorize(LedgerPolicy::configure, ()).await?;
    let boekjaar = beginbalans::first_boekjaar(user.vereniging_id).await?;
    let word = match session.get("locale").unwrap_or_default() {
        Locale::En => "Opening balance",
        Locale::Nl => "Beginbalans",
    };
    let entry = form.entry(&boekjaar, format!("{word} {}", boekjaar.label())).await?;
    JournalEntry::post(&user, "POST /beginbalans", entry).await?;

    Ok(redirect!(show))
}

/// Lists the files of a switch for the page: which boekjaar each holds.
async fn files(switch: &XafSwitch) -> laravel::Result<Vec<Value>> {
    Ok(switch
        .files()
        .await?
        .into_iter()
        .map(|file| json!({ "kind": file.kind, "fiscalYear": file.fiscal_year, "endsOn": file.ends_on }))
        .collect())
}
