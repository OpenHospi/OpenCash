// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The entries the register books: the yearly depreciation of every asset and a disposal.

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::{Amount, Cents, Side, Signed};

use super::{Asset, AssetDepreciation, AssetError, AssetId};
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, BoekjaarState, JournalEntry, JournalEntryId,
    KostenplaatsId, LedgerPolicy, NewEntry, NewLine, User, VerenigingId,
};

/// The accounts an asset's cost account books with, found by the RGS codes beside its own.
struct Accounts {
    cost: Account,
    contra: Account,
    expense: Account,
    /// The account of a disposal's result, by RGS code; looked up only when a disposal has one.
    result: String,
}

// NOTE: RGS 3.9: each asset group <B(Mva|Iva)xxx> keeps its cost on Vvp and its depreciation on Cae,
// writes off on WAfs(Amv|Aiv)xxx and books a disposal's result on WAfs(Rvm|Rvi)xxx.
async fn accounts(vereniging: VerenigingId, cost: AccountId) -> laravel::Result<Accounts> {
    let cost = Account::query()
        .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(cost))
        .first_or_fail()
        .await?;
    let group = cost.rgs_code.strip_suffix("Vvp").or_abort(500)?;
    let (kind, suffix) = group.split_at_checked(4).or_abort(500)?;
    let (expense, result) = if kind == "BMva" {
        ("WAfsAmv", "WAfsRvm")
    } else {
        ("WAfsAiv", "WAfsRvi")
    };
    let find = async |code: String| -> laravel::Result<Account> {
        Account::query()
            .filter(Account::vereniging_id.eq(vereniging) & Account::rgs_code.eq(code.as_str()))
            .order_by(Account::number)
            .first()
            .await?
            .ok_or_else(|| AssetError::NoAccount(code).into())
    };

    Ok(Accounts {
        contra: find(format!("{group}Cae")).await?,
        expense: find(format!("{expense}{suffix}")).await?,
        result: format!("{result}{suffix}"),
        cost,
    })
}

/// Returns the level-5 RGS mutatie code `suffix` under the account's code, where RGS has it.
async fn mutatie(account: &Account, suffix: &str) -> laravel::Result<Option<String>> {
    let code = format!("{}{suffix}", account.rgs_code);
    db::query!(
        "SELECT code FROM rgs_codes WHERE version = {account.rgs_version} AND code = {code}
            AND parent = {account.rgs_code} AND level = 5"
    )
    .scalar::<String>()
    .await
}

fn line(
    account: &Account,
    side: Side,
    cents: i64,
    kostenplaats: Option<KostenplaatsId>,
    rgs_mutatie: Option<String>,
) -> laravel::Result<NewLine> {
    Ok(NewLine {
        account: account.id,
        booking: Signed::new(side, Amount::new(cents).ok().or_abort(500)?),
        kostenplaats,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie,
        relatie: None,
    })
}

/// The asset's cost account: the account of the line it was made from.
async fn cost_account(asset: &Asset) -> laravel::Result<AccountId> {
    let vereniging = asset.vereniging_id;
    let line = asset.journal_line_id;
    db::query!("SELECT account_id FROM journal_lines WHERE vereniging_id = {vereniging} AND id = {line}")
        .scalar::<AccountId>()
        .await?
        .or_abort(500)
}

/// What is written off an asset in booked entries, `depreciated_before` included.
async fn written_off(asset: &Asset) -> laravel::Result<i64> {
    let (vereniging, id) = (asset.vereniging_id, asset.id);
    let booked = db::query!(
        "SELECT coalesce(sum(amount), 0)::bigint FROM asset_depreciations
          WHERE vereniging_id = {vereniging} AND asset_id = {id}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    asset.depreciated_before.get().checked_add(booked).or_abort(500)
}

/// One asset's line of the yearly depreciation.
#[derive(Debug)]
pub struct ProposedLine {
    pub asset: AssetId,
    pub kostenplaats: KostenplaatsId,
    pub cents: i64,
}

/// The one depreciation entry OpenCash proposes for a boekjaar.
#[derive(Debug)]
pub struct DepreciationProposal {
    pub boekjaar: Boekjaar,
    pub lines: Vec<ProposedLine>,
    /// The entry that booked it, once the penningmeester confirmed.
    pub booked: Option<JournalEntryId>,
}

impl Asset {
    /// Proposes the depreciation of `boekjaar` for every asset on the balance sheet, each the
    /// difference between what its schedule writes off through the boekjaar's last day and what
    /// was written off before.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a boekjaar of another vereniging and the database's error.
    pub async fn proposal(vereniging: VerenigingId, boekjaar: BoekjaarId) -> laravel::Result<DepreciationProposal> {
        let boekjaar = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(boekjaar))
            .first_or_fail()
            .await?;
        let booked = AssetDepreciation::query()
            .filter(AssetDepreciation::vereniging_id.eq(vereniging))
            .filter(AssetDepreciation::boekjaar_id.eq(boekjaar.id))
            .get()
            .await?;
        let assets = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::booked_on.le(boekjaar.ends_on))
            .filter(Self::disposed_on.is_null())
            .order_by(Self::id)
            .get()
            .await?;
        let mut lines = Vec::new();
        for asset in &assets {
            if booked.iter().any(|row| row.asset_id == asset.id) {
                continue;
            }
            let cents = asset
                .straight()?
                .accumulated(boekjaar.ends_on)?
                .checked_sub(written_off(asset).await?)
                .or_abort(500)?;
            if cents > 0 {
                lines.push(ProposedLine {
                    asset: asset.id,
                    kostenplaats: asset.kostenplaats_id,
                    cents,
                });
            }
        }

        Ok(DepreciationProposal {
            booked: booked.first().map(|row| row.journal_entry_id),
            boekjaar,
            lines,
        })
    }

    /// Books the proposed depreciation of an open boekjaar as one entry on its last day: each
    /// asset's share on the costs of its group and kostenplaats, against the group's cumulatieve
    /// afschrijvingen.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a boekjaar of another
    /// vereniging, a `422` when it is not open or nothing is left to write off,
    /// [`AssetError::NoAccount`] when a group lacks an account, and the errors of
    /// [`JournalEntry::post`].
    pub async fn depreciate(
        actor: &User,
        source: &str,
        boekjaar: BoekjaarId,
        description: String,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let proposal = Self::proposal(vereniging, boekjaar).await?;
        (proposal.boekjaar.state == BoekjaarState::Open && !proposal.lines.is_empty())
            .then_some(())
            .or_abort(422)?;
        let mut lines: Vec<NewLine> = Vec::new();
        for proposed in &proposal.lines {
            let asset = Self::query()
                .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(proposed.asset))
                .first_or_fail()
                .await?;
            let accounts = accounts(vereniging, cost_account(&asset).await?).await?;
            lines.push(line(
                &accounts.expense,
                Side::Debit,
                proposed.cents,
                Some(proposed.kostenplaats),
                None,
            )?);
            let afs = mutatie(&accounts.contra, "Afs").await?;
            match lines
                .iter_mut()
                .find(|line| line.account == accounts.contra.id && line.booking.side == Side::Credit)
            {
                Some(contra) => {
                    let total = contra.booking.amount.get().checked_add(proposed.cents).or_abort(500)?;
                    contra.booking = Signed::new(Side::Credit, Amount::new(total).ok().or_abort(500)?);
                }
                None => lines.push(line(&accounts.contra, Side::Credit, proposed.cents, None, afs)?),
            }
        }
        let entry = JournalEntry::post(
            actor,
            source,
            NewEntry::new(proposal.boekjaar.ends_on, description, lines)?,
        )
        .await?;
        for proposed in proposal.lines {
            create!(AssetDepreciation {
                asset_id: proposed.asset,
                boekjaar_id: entry.boekjaar_id,
                journal_entry_id: entry.id,
                amount: Cents::new(proposed.cents)?,
            })
            .await?;
        }
        AuditRecord::write(
            Some(actor.id),
            AuditAction::AssetsDepreciated,
            entry.id.into(),
            Some(source),
        )
        .await?;

        Ok(entry)
    }
}

/// A disposal or sale still to book.
#[derive(Debug)]
pub struct Disposal {
    pub on: Date,
    /// What the asset brought in, without btw; zero for an asset thrown away.
    pub proceeds: i64,
    /// The balans account the proceeds are received on.
    pub account: Option<AccountId>,
    /// Whether btw was charged on the sale, for the herziening of art. 13a.
    pub sale_taxed: bool,
}

impl Asset {
    /// Returns the result of disposing of the asset on `on` for `proceeds`: positive a gain,
    /// negative a loss, against its book value after the depreciation up to that month.
    ///
    /// # Errors
    ///
    /// Returns an overflow and the database's error.
    pub async fn disposal_result(&self, on: Date, proceeds: i64) -> laravel::Result<(i64, i64)> {
        let written = written_off(self).await?.max(self.straight()?.accumulated(on)?);
        let book_value = self.cost.get().checked_sub(written).or_abort(500)?;

        Ok((book_value, proceeds.checked_sub(book_value).or_abort(500)?))
    }

    /// Books the disposal or sale of an asset in one entry on its date: the depreciation since the
    /// last one, the asset off its cost and cumulatieve afschrijvingen, the proceeds on their
    /// account, and the difference with the book value as a gain or a loss.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` may not book, a `404` for an asset of another vereniging or one
    /// disposed of already, [`AssetError::TooEarly`], [`AssetError::NoProceedsAccount`],
    /// [`AssetError::NoAccount`], and the errors of [`JournalEntry::post`].
    // NOTE: BW 2:368 lid 1 onder b and d: the overview of the vaste activa shows the disposals and
    // the depreciation of the year apart, so each gets its own line and RGS mutatie code.
    pub async fn dispose(
        actor: &User,
        source: &str,
        id: AssetId,
        disposal: Disposal,
        description: String,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::book, ()).await?;
        let vereniging = actor.vereniging_id;
        let asset = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .filter(Self::disposed_on.is_null())
            .lock_for_update()
            .first_or_fail()
            .await?;
        let on = disposal.on;
        let last = db::query!(
            "SELECT max(b.ends_on) FROM asset_depreciations d
               JOIN boekjaren b ON b.vereniging_id = d.vereniging_id AND b.id = d.boekjaar_id
              WHERE d.vereniging_id = {vereniging} AND d.asset_id = {id}"
        )
        .scalar::<Option<Date>>()
        .await?
        .flatten();
        if on < asset.booked_on || last.is_some_and(|last| on <= last) {
            return Err(AssetError::TooEarly.into());
        }
        let proceeds_account = match (disposal.proceeds, disposal.account) {
            (0, _) => None,
            (_, Some(account)) => Some(
                Account::query()
                    .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(account))
                    .filter(Account::rgs_code.like("B%"))
                    .first()
                    .await?
                    .ok_or(AssetError::NoProceedsAccount)?,
            ),
            (_, None) => return Err(AssetError::NoProceedsAccount.into()),
        };
        let accounts = accounts(vereniging, cost_account(&asset).await?).await?;
        let before = written_off(&asset).await?;
        let now = asset.straight()?.accumulated(on)?.max(before);
        let year = now.checked_sub(before).or_abort(500)?;
        let (_, result) = asset.disposal_result(on, disposal.proceeds).await?;
        let kostenplaats = Some(asset.kostenplaats_id);
        let mut lines = Vec::new();
        if year > 0 {
            lines.push(line(&accounts.expense, Side::Debit, year, kostenplaats, None)?);
            lines.push(line(
                &accounts.contra,
                Side::Credit,
                year,
                None,
                mutatie(&accounts.contra, "Afs").await?,
            )?);
        }
        if now > 0 {
            lines.push(line(
                &accounts.contra,
                Side::Debit,
                now,
                None,
                mutatie(&accounts.contra, "Dca").await?,
            )?);
        }
        lines.push(line(
            &accounts.cost,
            Side::Credit,
            asset.cost.get(),
            None,
            mutatie(&accounts.cost, "Des").await?,
        )?);
        if let Some(account) = &proceeds_account {
            lines.push(line(account, Side::Debit, disposal.proceeds, None, None)?);
        }
        if result != 0 {
            let account = Account::query()
                .filter(Account::vereniging_id.eq(vereniging) & Account::rgs_code.eq(accounts.result.as_str()))
                .order_by(Account::number)
                .first()
                .await?
                .ok_or(AssetError::NoAccount(accounts.result))?;
            let side = if result > 0 { Side::Credit } else { Side::Debit };
            lines.push(line(
                &account,
                side,
                result.checked_abs().or_abort(500)?,
                kostenplaats,
                None,
            )?);
        }
        let entry = JournalEntry::post(actor, source, NewEntry::new(on, description, lines)?).await?;
        if year > 0 {
            create!(AssetDepreciation {
                asset_id: id,
                boekjaar_id: entry.boekjaar_id,
                journal_entry_id: entry.id,
                amount: Cents::new(year)?,
            })
            .await?;
        }
        let row = Self::query().filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id));
        let (disposed_on, proceeds, sale_taxed, disposal_entry_id) = (
            Some(on),
            Some(Cents::new(disposal.proceeds)?),
            disposal.sale_taxed,
            Some(entry.id),
        );
        update!(row {
            disposed_on,
            proceeds,
            sale_taxed,
            disposal_entry_id
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::AssetDisposed, id.into(), Some(source)).await?;

        Ok(entry)
    }
}
