// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The resultaatbestemming: one entry on the last day of the boekjaar that moves its result from
//! the account of the result into the reserves.

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model};
use laravel::prelude::*;
use opencash_money::{Amount, Cents, Side, Signed};
use serde::Serialize;

use super::movement::{ALGEMENE_RESERVE, RESULT, balance_on, reserve_accounts};
use super::{Flow, Reserve, Via, mutatie};
use crate::models::report;
use crate::models::{
    AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarId, BoekjaarState, JournalEntry, JournalEntryId,
    KostenplaatsId, LedgerPolicy, NewEntry, NewLine, User, VerenigingId,
};

/// The entry that booked the resultaatbestemming of a boekjaar.
#[model(table = "resultaatbestemmingen")]
pub struct Resultaatbestemming {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub journal_entry_id: JournalEntryId,
}

/// What the resultaatbestemming adds to and withdraws from one bestemmingsreserve, in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BestemmingLine {
    pub account: AccountId,
    pub added: Cents,
    pub withdrawn: Cents,
}

/// The resultaatbestemming of a boekjaar as OpenCash proposes it, or as it was booked.
#[derive(Debug, Serialize)]
pub struct BestemmingProposal {
    /// The result of the boekjaar, a profit positive.
    pub result: Cents,
    /// A line per bestemmingsreserve; a withdrawal is proposed for the costs on its kostenplaats.
    pub lines: Vec<BestemmingLine>,
    /// The algemene reserve that takes the rest, if the chart has one.
    pub rest_to: Option<AccountId>,
    /// The entry that booked it, while it is not reversed.
    pub entry: Option<JournalEntryId>,
}

/// What the penningmeester confirms.
#[derive(Debug)]
pub struct Bestemming {
    pub lines: Vec<BestemmingLine>,
    pub description: String,
}

/// Why a resultaatbestemming cannot be booked.
#[derive(Debug, thiserror::Error, Status)]
pub enum BestemmingError {
    #[error("the chart of accounts has no account with RGS code {0}")]
    #[status(422)]
    NoAccount(&'static str),
    #[error("a resultaatbestemming of this boekjaar is booked already")]
    #[status(422)]
    Booked,
    #[error("an addition or withdrawal is below zero, or goes to the algemene reserve")]
    #[status(422)]
    Line,
    #[error("the resultaatbestemming moves nothing")]
    #[status(422)]
    Nothing,
}

impl Resultaatbestemming {
    /// Returns the booked resultaatbestemming of `boekjaar` that is not reversed.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn booked(boekjaar: &Boekjaar) -> laravel::Result<Option<JournalEntryId>> {
        let (vereniging, id) = (boekjaar.vereniging_id, boekjaar.id);
        db::query!(
            "SELECT b.journal_entry_id FROM resultaatbestemmingen b
              WHERE b.vereniging_id = {vereniging} AND b.boekjaar_id = {id}
                AND NOT EXISTS (SELECT FROM journal_entries r
                                 WHERE r.vereniging_id = b.vereniging_id AND r.reverses = b.journal_entry_id)
              ORDER BY b.id DESC LIMIT 1"
        )
        .scalar::<JournalEntryId>()
        .await
    }

    /// Proposes the resultaatbestemming of `boekjaar`: per bestemmingsreserve with a kostenplaats
    /// the net lasten on that kostenplaats as a withdrawal, at most what the reserve holds, and
    /// the rest to the algemene reserve.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a key error when a name does not decrypt.
    // NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-16; decision on #108, 2026-12-19): costs for a
    // reserve's purpose stay in the result, and OpenCash proposes the withdrawal; people decide.
    pub async fn propose(boekjaar: &Boekjaar) -> laravel::Result<BestemmingProposal> {
        let vereniging = boekjaar.vereniging_id;
        let reserves = reserve_accounts(vereniging).await?;
        let details = Reserve::query()
            .filter(Reserve::vereniging_id.eq(vereniging))
            .get()
            .await?;
        let mut lines = Vec::new();
        for reserve in reserves.iter().filter(|reserve| reserve.rgs_code != ALGEMENE_RESERVE) {
            let kostenplaats = details
                .iter()
                .find(|detail| detail.account_id == reserve.id)
                .and_then(|detail| detail.kostenplaats_id);
            let withdrawn = match kostenplaats {
                Some(kostenplaats) => {
                    let costs = net_lasten(vereniging, boekjaar.id, kostenplaats).await?;
                    costs.clamp(
                        Cents::ZERO,
                        balance_on(vereniging, reserve.id, boekjaar.ends_on)
                            .await?
                            .max(Cents::ZERO),
                    )
                }
                None => Cents::ZERO,
            };
            lines.push(BestemmingLine {
                account: reserve.id,
                added: Cents::ZERO,
                withdrawn,
            });
        }

        Ok(BestemmingProposal {
            result: report::result(boekjaar).await?.saldo,
            lines,
            rest_to: reserves
                .iter()
                .find(|reserve| reserve.rgs_code == ALGEMENE_RESERVE)
                .map(|reserve| reserve.id),
            entry: Self::booked(boekjaar).await?,
        })
    }

    /// Books the resultaatbestemming of the open boekjaar `boekjaar` as one entry on its last day:
    /// the result leaves the account of the result, the additions and withdrawals go to their
    /// reserves, and the rest to the algemene reserve. The result itself does not change.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when the boekjaar is not an
    /// open one of the vereniging or a line names no bestemmingsreserve, a [`BestemmingError`],
    /// and the errors of [`JournalEntry::post`].
    // NOTE: BW 2:373 lid 1 onder g and docs/ARCHITECTURE.md 4.8: the addition to a
    // bestemmingsreserve is resultaatbestemming under the result, never a cost.
    pub async fn book(
        actor: &User,
        source: &str,
        boekjaar: BoekjaarId,
        bestemming: Bestemming,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let boekjaar = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::id.eq(boekjaar))
            .filter(Boekjaar::state.eq(BoekjaarState::Open))
            .first_or_fail()
            .await?;
        if Self::booked(&boekjaar).await?.is_some() {
            return Err(BestemmingError::Booked.into());
        }
        let reserves = reserve_accounts(vereniging).await?;
        let general = reserves
            .iter()
            .find(|reserve| reserve.rgs_code == ALGEMENE_RESERVE)
            .ok_or(BestemmingError::NoAccount(ALGEMENE_RESERVE))?;
        let carrier = report::result_account(&boekjaar)
            .await?
            .ok_or(BestemmingError::NoAccount(RESULT))?;
        let result = report::result(&boekjaar).await?.saldo;
        let mut rest = result;
        let mut lines = Vec::new();
        for line in &bestemming.lines {
            let reserve = reserves
                .iter()
                .find(|reserve| reserve.id == line.account && reserve.rgs_code != ALGEMENE_RESERVE)
                .or_abort(404)?;
            if line.added < Cents::ZERO || line.withdrawn < Cents::ZERO {
                return Err(BestemmingError::Line.into());
            }
            rest = rest
                .checked_sub(line.added)
                .and_then(|rest| rest.checked_add(line.withdrawn))
                .ok()
                .or_abort(422)?;
            for (cents, side, flow) in [
                (line.added, Side::Credit, Flow::In),
                (line.withdrawn, Side::Debit, Flow::Out),
            ] {
                if cents > Cents::ZERO {
                    lines.push(equity_line(
                        reserve.id,
                        side,
                        Amount::try_from(cents)?,
                        mutatie(&reserve.rgs_code, flow, Via::Bestemming),
                    ));
                }
            }
        }
        if rest != Cents::ZERO {
            let (side, flow) = if rest > Cents::ZERO {
                (Side::Credit, Flow::In)
            } else {
                (Side::Debit, Flow::Out)
            };
            lines.push(equity_line(
                general.id,
                side,
                rest.magnitude(),
                mutatie(ALGEMENE_RESERVE, flow, Via::Bestemming),
            ));
        }
        // The account of the result gives up the whole result: a profit debit, a loss credit.
        if result != Cents::ZERO {
            let side = if result > Cents::ZERO {
                Side::Debit
            } else {
                Side::Credit
            };
            lines.push(equity_line(
                carrier,
                side,
                result.magnitude(),
                mutatie(RESULT, Flow::Out, Via::Bestemming),
            ));
        }
        if lines.is_empty() {
            return Err(BestemmingError::Nothing.into());
        }
        let entry = NewEntry::new(boekjaar.ends_on, bestemming.description, lines)?;
        let posted = JournalEntry::post(actor, source, entry).await?;
        let row = create!(Self {
            boekjaar_id: boekjaar.id,
            journal_entry_id: posted.id,
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::ResultaatbestemmingBooked,
            row.id,
            Some(source),
        )
        .await?;

        Ok(posted)
    }
}

fn equity_line(account: AccountId, side: Side, amount: Amount, rgs_mutatie: Option<String>) -> NewLine {
    NewLine {
        account,
        booking: Signed::new(side, amount),
        kostenplaats: None,
        subkostenplaats: None,
        btw_code: None,
        rgs_mutatie,
        relatie: None,
    }
}

/// Sums the lasten minus the baten booked on `kostenplaats` in the boekjaar, debit positive.
async fn net_lasten(
    vereniging: VerenigingId,
    boekjaar: BoekjaarId,
    kostenplaats: KostenplaatsId,
) -> laravel::Result<Cents> {
    db::query!(
        "SELECT coalesce(sum(l.amount), 0)::bigint
           FROM ledger_lines l
           JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
           LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id AND s.boekjaar_id = l.boekjaar_id
                                        AND s.account_id = l.account_id
          WHERE l.vereniging_id = {vereniging} AND l.boekjaar_id = {boekjaar}
            AND l.kostenplaats_id = {kostenplaats} AND coalesce(s.rgs_code, a.rgs_code) LIKE 'W%'"
    )
    .scalar::<Cents>()
    .await
    .map(Option::unwrap_or_default)
}
