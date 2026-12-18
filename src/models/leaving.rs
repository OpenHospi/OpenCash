// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A vereniging that leaves OpenCash: its own end date, the days it stays readable after it, and
//! the day from which a person of the OpenCash team may delete it (docs/ARCHITECTURE.md 4.11).

use laravel::auth::{Authorizable, policy};
use laravel::db::{self, AssertSqlSafe, col};
use laravel::errors::Status;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil::Date;

use super::{AuditAction, AuditRecord, RoleKind, User, Vereniging, VerenigingId, today};

/// The days after the end date that everything stays readable and the export downloads.
// NOTE: Verordening (EU) 2023/2854 art. 25 lid 2 onder a and g; verwerkersovereenkomst art. 15 lid 4.
pub const READ_ONLY_DAYS: i32 = 30;
/// The days after the vereffening ended that the vereffenaar or bewaarder downloads the export.
// NOTE: BW 2:24 (the bewaarder keeps the books seven years); verwerkersovereenkomst art. 17 lid 3.
pub const LIQUIDATION_DAYS: i32 = 90;

/// Why the end date cannot be set.
#[derive(Debug, thiserror::Error, Status)]
pub enum LeaveError {
    #[error("the end date lies in the past")]
    #[status(422)]
    Past,
    #[error("the end date has passed, so it no longer moves")]
    #[status(422)]
    Passed,
    #[error("the vereniging left OpenCash and reads only")]
    #[status(403)]
    ReadOnly,
}

/// Who may set the end date: the penningmeester and the bestuur.
pub struct LeavePolicy;

#[policy]
impl LeavePolicy {
    /// Allows the penningmeester and the other bestuursleden (verwerkersovereenkomst art. 15 lid 2).
    pub async fn leave(user: &User) -> laravel::Result<bool> {
        let role = user.role().await?;

        Ok(role.is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::Bestuur)))
    }
}

impl Vereniging {
    /// Sets the last day everything works for `actor`'s vereniging, today or later, while the end
    /// date set before has not passed. The bestuur confirmed that the vereniging keeps its
    /// administratie itself, which the validation of the form requires.
    ///
    /// # Errors
    ///
    /// Returns a `403` for a user who is no bestuurslid, [`LeaveError`] for a date in the past or an
    /// end date that passed, and the database's error.
    // NOTE: verwerkersovereenkomst art. 15 lid 2 and 3; BW 2:10 lid 3 and AWR art. 52 lid 4 keep the
    // bewaarplicht with the vereniging.
    pub async fn leave(actor: &User, leaves_on: Date) -> laravel::Result<()> {
        actor.authorize(LeavePolicy::leave, ()).await?;
        let today = today()?;
        if leaves_on < today {
            return Err(LeaveError::Past.into());
        }
        let current = Self::find_or_fail(actor.vereniging_id).await?;
        if current.leaves_on.is_some_and(|on| on < today) {
            return Err(LeaveError::Passed.into());
        }
        let vereniging = Self::query().filter(Self::id.eq(actor.vereniging_id));
        update!(vereniging {
            leaves_on: Some(leaves_on)
        })
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::LeaveDateSet,
            actor.vereniging_id.into(),
            None,
        )
        .await
    }

    /// Records the day the vereffening of a dissolved vereniging ended, as the vereffenaar reported
    /// it or the handelsregister shows it; the OpenCash team runs this from the console.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: BW 2:19 lid 5: a dissolved vereniging exists while it is liquidated, so everything works
    // until this day; verwerkersovereenkomst art. 17 lid 3.
    pub async fn liquidated(id: VerenigingId, ended_on: Date, source: &str) -> laravel::Result<()> {
        let vereniging = Self::query().filter(Self::id.eq(id));
        update!(vereniging {
            liquidation_ended_on: Some(ended_on)
        })
        .await?;

        AuditRecord::write(None, AuditAction::LiquidationEnded, id.into(), Some(source)).await
    }

    /// The first day on which nothing changes any more: the day after the end date or after the
    /// vereffening ended, whichever comes first.
    pub fn read_only_from(&self) -> Option<Date> {
        [self.leaves_on, self.liquidation_ended_on]
            .into_iter()
            .flatten()
            .min()
            .and_then(|last| last.tomorrow().ok())
    }

    /// The first day on which a person of the OpenCash team may start the deletion: after the
    /// 30 days after the end date, or the 90 days after the vereffening ended.
    pub fn deletable_from(&self) -> Option<Date> {
        let after = |last: Option<Date>, days: i32| last.and_then(|last| last.checked_add((days + 1).days()).ok());

        [
            after(self.leaves_on, READ_ONLY_DAYS),
            after(self.liquidation_ended_on, LIQUIDATION_DAYS),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

/// Every table that holds rows of a vereniging, each before the tables it refers to, so one
/// statement per table deletes the vereniging whole.
pub const TENANT_TABLES: [&str; 30] = [
    "bank_files",
    "bank_lines",
    "bank_statements",
    "bank_accounts",
    "documents",
    "invitations",
    "begroting_regels",
    "begrotingen",
    "concepts",
    "btw_status",
    "aangifteschema",
    "issuers",
    "sign_in_domains",
    "recovery_codes",
    "known_devices",
    "passkey_resets",
    "passkeys",
    "journal_lines",
    "journal_entries",
    "boekjaar_reopenings",
    "boekjaar_accounts",
    "boekjaren",
    "audit_records",
    "accounts",
    "kostenplaatsgroepen",
    "subkostenplaatsen",
    "kostenplaatsen",
    "roles",
    "users",
    "data_keys",
];

impl Vereniging {
    /// Deletes every row of the current vereniging, as the owner of the tables. Their triggers keep
    /// posted entries, bank lines and the audit chain; they are off for this transaction only.
    ///
    /// # Errors
    ///
    /// Returns the database's error, which rolls the whole deletion back.
    // NOTE: PostgreSQL 18 documentation, ALTER TABLE ... DISABLE TRIGGER USER: only the owner may, it
    // leaves the foreign keys on, and a rollback turns the triggers on again.
    pub async fn erase(vereniging: VerenigingId) -> laravel::Result<()> {
        let triggers = |state: &str| -> String {
            TENANT_TABLES
                .iter()
                .chain(&["verenigingen"])
                .map(|table| format!("ALTER TABLE {table} {state} TRIGGER USER;"))
                .collect()
        };
        db::default_connection()?
            .query(AssertSqlSafe(triggers("DISABLE")))
            .unprepared()
            .await?;
        for table in TENANT_TABLES {
            db::table(table)
                .filter(col("vereniging_id").eq(vereniging))
                .delete()
                .await?;
        }
        db::query!("DELETE FROM verenigingen WHERE id = {vereniging}")
            .statement()
            .await?;
        // The deferred foreign keys run now, as a table with pending trigger events stays as it is.
        db::query!("SET CONSTRAINTS ALL IMMEDIATE").statement().await?;
        db::default_connection()?
            .query(AssertSqlSafe(triggers("ENABLE")))
            .unprepared()
            .await?;

        Ok(())
    }
}
