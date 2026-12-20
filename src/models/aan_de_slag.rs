// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The "Aan de slag" list of the penningmeester of an approved vereniging: the work after the
//! signup, each item done from the data it describes or skipped by the penningmeester.

use laravel::auth::{Authorizable, policy};
use laravel::db::{self, Json};
use laravel::model::update;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::beginbalans::{first_boekjaar, opening_entry};
use super::xaf_switch::startable;
use super::{
    BankStatement, Invitation, Issuer, IssuerKind, LedgerPolicy, MollieConnection, Role, RoleKind, User, Vereniging,
    VerenigingId, VerenigingStatus, XafSwitch,
};

/// An item of the list, in the order it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StartItem {
    /// The switch from another package with an XAF file, first because it closes once anything
    /// is booked.
    Overstap,
    /// The boekjaar and its beginbalans.
    Beginbalans,
    /// The vereniging's Congressus website as its sign-in issuer.
    Congressus,
    /// The vereniging's own Mollie account, through Mollie Connect.
    Mollie,
    /// The first bank statement.
    Bank,
    /// The other bestuursleden, invited.
    Bestuur,
}

impl StartItem {
    pub const ALL: [Self; 6] = [
        Self::Overstap,
        Self::Beginbalans,
        Self::Congressus,
        Self::Mollie,
        Self::Bank,
        Self::Bestuur,
    ];

    /// Returns the name the list stores the item under.
    fn key(self) -> &'static str {
        match self {
            Self::Overstap => "overstap",
            Self::Beginbalans => "beginbalans",
            Self::Congressus => "congressus",
            Self::Mollie => "mollie",
            Self::Bank => "bank",
            Self::Bestuur => "bestuur",
        }
    }

    /// Tells whether the vereniging did the work of the item.
    async fn done(self, vereniging: VerenigingId) -> laravel::Result<bool> {
        match self {
            Self::Overstap => Ok(XafSwitch::of(vereniging)
                .await?
                .is_some_and(|switch| switch.journal_entry_id.is_some())),
            Self::Beginbalans => Ok(opening_entry(&first_boekjaar(vereniging).await?).await?.is_some()),
            Self::Congressus => {
                Issuer::query()
                    .filter(Issuer::vereniging_id.eq(vereniging) & Issuer::kind.eq(IssuerKind::Congressus))
                    .exists()
                    .await
            }
            Self::Mollie => Ok(MollieConnection::of(vereniging).await?.is_some()),
            Self::Bank => {
                BankStatement::query()
                    .filter(BankStatement::vereniging_id.eq(vereniging))
                    .exists()
                    .await
            }
            Self::Bestuur => {
                let invited = Invitation::query()
                    .filter(Invitation::vereniging_id.eq(vereniging) & Invitation::kind.eq(RoleKind::Bestuur))
                    .exists()
                    .await?;
                Ok(invited
                    || Role::query()
                        .filter(Role::vereniging_id.eq(vereniging) & Role::kind.eq(RoleKind::Bestuur))
                        .exists()
                        .await?)
            }
        }
    }
}

/// An item with whether it is done and whether the penningmeester skipped it.
#[derive(Debug, Serialize)]
pub struct StartStep {
    pub item: StartItem,
    pub done: bool,
    pub skipped: bool,
}

impl Vereniging {
    /// Lists the items of the "Aan de slag" list with their state. The switch shows only while
    /// it is done or still possible.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: owner, 2026-12-20 (#1177): the XAF switch works only before the first booking, so the
    // list offers it first and drops it once it no longer can be done.
    pub async fn start_steps(&self) -> laravel::Result<Vec<StartStep>> {
        let mut steps = Vec::with_capacity(StartItem::ALL.len());
        for item in StartItem::ALL {
            let done = item.done(self.id).await?;
            if item == StartItem::Overstap && !done && startable(self.id).await?.is_none() {
                continue;
            }
            steps.push(StartStep {
                item,
                done,
                skipped: self.skipped_start_items.contains(&item),
            });
        }

        Ok(steps)
    }

    /// Skips `item` of the list, for the penningmeester `actor`.
    ///
    /// # Errors
    ///
    /// Returns a `403` for anyone but the penningmeester, and the database's error.
    pub async fn skip_start_item(actor: &User, item: StartItem) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let (id, item) = (actor.vereniging_id, item.key());
        // One statement, so two skips at once both stay.
        db::query!(
            "UPDATE verenigingen SET skipped_start_items = skipped_start_items || to_jsonb({item}::text)
             WHERE id = {id} AND NOT skipped_start_items @> jsonb_build_array({item}::text)"
        )
        .statement()
        .await?;

        Ok(())
    }

    /// Shows every skipped item of the list again, for the penningmeester `actor`.
    ///
    /// # Errors
    ///
    /// Returns a `403` for anyone but the penningmeester, and the database's error.
    pub async fn show_start_items(actor: &User) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = Self::query().filter(Self::id.eq(actor.vereniging_id));
        let skipped_start_items = Json(Vec::<StartItem>::new());
        update!(vereniging { skipped_start_items }).await?;

        Ok(())
    }
}

/// Who sees the "Aan de slag" list.
pub struct StartPolicy;

#[policy]
impl StartPolicy {
    /// Allows the penningmeester and, read-only, the aspirant-penningmeester of an approved
    /// vereniging.
    // NOTE: #585 (owner, 2026-12-18): nothing shows while the vereniging is pending.
    pub async fn view(user: &User) -> laravel::Result<bool> {
        let reader = user
            .role()
            .await?
            .is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::AspirantPenningmeester));
        if !reader {
            return Ok(false);
        }

        Ok(Vereniging::find_or_fail(user.vereniging_id).await?.status == VerenigingStatus::Active)
    }
}
