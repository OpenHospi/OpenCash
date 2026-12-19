// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Mollie-saldo account beside Mollie's own balance, and the reason a boekjaar closed while
//! they differed (`docs/ARCHITECTURE.md` 5.1).

use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::encryption;
use crate::models::boekjaar::today;
use crate::models::{
    AuditAction, AuditRecord, BoekjaarId, MollieConnection, MollieConnectionError, User, UserId, VerenigingId,
};
use crate::mollie;
use opencash_money::Cents;

super::id! {
    /// Identifies the reason a boekjaar closed despite a warning.
    ClosingReasonId
}

/// Why the penningmeester closed a boekjaar despite a warning: the Mollie difference, or none when
/// it agreed or Mollie could not be reached, the year-end points left unticked, and the reason
/// encrypted.
#[model(table = "boekjaar_closing_reasons")]
pub struct ClosingReason {
    pub id: ClosingReasonId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub closed_by: UserId,
    pub mollie_difference: Option<Cents>,
    pub open_points: i16,
    pub reason: Vec<u8>,
}

/// The Mollie-saldo account beside Mollie's balance at the end of a day, in cents, debit
/// positive.
#[derive(Debug)]
pub struct MollieReconciliation {
    pub on: Date,
    /// Mollie's balance, available and pending together.
    pub mollie: i64,
    /// The Mollie-saldo account up to and including the day.
    pub ledger: i64,
}

impl MollieReconciliation {
    /// Returns how much more Mollie holds than the books show; negative when it holds less.
    ///
    /// # Errors
    ///
    /// Returns a `500` when the difference does not fit in cents.
    pub fn difference(&self) -> laravel::Result<i64> {
        self.mollie.checked_sub(self.ledger).or_abort(500)
    }
}

/// What the Mollie check found for a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MollieCheck {
    /// No Mollie-saldo account to compare, or the two agree.
    Agrees,
    /// Mollie holds this many cents more than the books, or less when negative.
    Differs(i64),
    /// Mollie could not be asked, so nothing is known.
    Unreachable,
}

impl MollieConnection {
    /// Compares the Mollie-saldo account with Mollie's balance at the end of `on`; for today or a
    /// later day with the balance as it stands now. `None` until the Mollie-saldo account is chosen.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`MollieConnection::access`], a [`MollieConnectionError::Mollie`]
    /// when Mollie refuses or does not answer, and the database's error.
    // NOTE: Mollie OpenAPI, operations `get-primary-balance` (now) and `get-balance-report` (a
    // past day, whose `close` totals are the balance at its end in Europe/Amsterdam).
    pub async fn reconcile(&mut self, on: Date) -> laravel::Result<Option<MollieReconciliation>> {
        let Some(account) = self.account_id else {
            return Ok(None);
        };
        let today = today()?;
        let on = on.min(today);
        let access = self.access().await?;
        let mollie = if on < today {
            mollie::balance_report(&access, on)
                .await
                .and_then(|report| report.closing_cents())
        } else {
            mollie::primary_balance(&access)
                .await
                .and_then(|balance| balance.cents())
        }
        .map_err(MollieConnectionError::Mollie)?;
        let ledger = db::query!(
            "SELECT coalesce(sum(amount), 0)::bigint FROM ledger_lines
              WHERE vereniging_id = {self.vereniging_id} AND account_id = {account} AND booked_on <= {on}"
        )
        .scalar::<i64>()
        .await?
        .or_abort(500)?;

        Ok(Some(MollieReconciliation { on, mollie, ledger }))
    }

    /// Checks the Mollie-saldo account of `vereniging` against Mollie at the end of `on`.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) and the database's error; Mollie's own
    /// failures are [`MollieCheck::Unreachable`].
    pub async fn check(vereniging: VerenigingId, on: Date) -> laravel::Result<MollieCheck> {
        let Some(mut connection) = Self::of(vereniging).await? else {
            return Ok(MollieCheck::Agrees);
        };
        match connection.reconcile(on).await {
            Ok(None) => Ok(MollieCheck::Agrees),
            Ok(Some(reconciliation)) => Ok(match reconciliation.difference()? {
                0 => MollieCheck::Agrees,
                difference => MollieCheck::Differs(difference),
            }),
            // NOTE: .claude/rules/reliability.md: an outage is shown as such, never as agreement.
            Err(error) if error.downcast_ref::<MollieConnectionError>().is_some() => Ok(MollieCheck::Unreachable),
            Err(error) => Err(error),
        }
    }
}

impl ClosingReason {
    /// Keeps why `actor` closes the boekjaar `boekjaar` despite `check` or `open` unticked
    /// year-end points, with an audit record for each warning.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the reason cannot be encrypted, a
    /// `500` when `open` does not fit, and the database's error.
    pub async fn keep(
        actor: &User,
        boekjaar: BoekjaarId,
        check: MollieCheck,
        open: usize,
        reason: &str,
    ) -> laravel::Result<()> {
        let vereniging = actor.vereniging_id;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('boekjaar_closing_reasons_id_seq')")
            .scalar::<ClosingReasonId>()
            .await?
            .or_abort(500)?;
        create!(ClosingReason {
            id,
            vereniging_id: vereniging,
            boekjaar_id: boekjaar,
            closed_by: actor.id,
            mollie_difference: match check {
                MollieCheck::Differs(difference) => Some(Cents::new(difference)?),
                MollieCheck::Agrees | MollieCheck::Unreachable => None,
            },
            open_points: i16::try_from(open).ok().or_abort(500)?,
            reason: encryption::encrypt(
                vereniging,
                &encryption::record("boekjaar_closing_reasons", id, "reason"),
                reason.as_bytes(),
            )
            .await?,
        })
        .await?;
        if check != MollieCheck::Agrees {
            AuditRecord::write(Some(actor.id), AuditAction::MollieDifferenceAccepted, id.into(), None).await?;
        }
        if open > 0 {
            AuditRecord::write(Some(actor.id), AuditAction::YearEndPointsAccepted, id.into(), None).await?;
        }

        Ok(())
    }
}
