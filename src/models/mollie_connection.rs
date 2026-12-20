// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_money::{Amount, Side, Signed};
use serde::{Deserialize, Serialize};

use crate::config::mollie::Mollie;
use crate::encryption::{self, KeyError};
use crate::models::boekjaar::today;
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, Boekjaar, BoekjaarState, Boekjaren, IntegrationPolicy, JournalEntry,
    JournalEntryId, MollieInvoice, MollieSettlement, MollieTransaction, NewEntry, NewLine, User, UserId, VerenigingId,
    XafSwitch,
};
use crate::mollie::{self, MollieError, Organization, Tokens};

/// The vereniging's own Mollie account, connected through Mollie Connect (`docs/ARCHITECTURE.md`
/// 5.1). A vereniging has at most one.
#[model(table = "mollie_connections")]
pub struct MollieConnection {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Encrypted as record `mollie_connections/<id>/refresh_token`; never shown or logged.
    pub refresh_token: Vec<u8>,
    /// The Mollie organisation's id and name, encrypted as record
    /// `mollie_connections/<id>/organization`.
    pub organization: Vec<u8>,
    pub connected_by: UserId,
    #[default]
    pub connected_at: Timestamp,
    /// The id of the Mollie website profile Congressus takes its payments through.
    #[default]
    pub congressus_profile: Option<String>,
    /// The day the pull reads back to, the proposed start from the moment Mollie is connected.
    #[default]
    pub pull_from: Option<Date>,
    /// The newest balance transaction the scheduled pull has read.
    #[default]
    pub pulled_until: Option<String>,
    /// The ledger account of the Mollie-saldo, under RGS `BVorTusTon`; set at connecting when the
    /// vereniging has exactly one, else chosen by the penningmeester.
    #[default]
    pub account_id: Option<AccountId>,
    /// Why the penningmeester kept a start after the proposed day, encrypted as record
    /// `mollie_connections/<id>/start_reason`.
    #[default]
    pub start_reason: Option<Vec<u8>>,
    /// The entry that brought the Mollie-saldo account to Mollie's balance at the start.
    #[default]
    pub opening_entry_id: Option<JournalEntryId>,
    /// When Mollie's balance at the start agreed with the books, so no opening entry is due.
    #[default]
    pub opening_agreed_at: Option<Timestamp>,
    /// The penningmeester who turned on booking the proposals without a click; off when empty.
    #[default]
    pub automatic_by: Option<UserId>,
    #[default]
    pub automatic_at: Option<Timestamp>,
    /// The Mollie webhook subscription that starts the pull sooner.
    #[default]
    pub webhook_id: Option<String>,
    /// Its signing secret, encrypted as record `mollie_connections/<id>/webhook_secret`.
    #[default]
    pub webhook_secret: Option<Vec<u8>>,
}

/// Why connecting or disconnecting Mollie did not happen.
#[derive(Debug, thiserror::Error, Status)]
pub enum MollieConnectionError {
    /// This server has no Mollie Connect app.
    #[error("this server has no Mollie Connect app")]
    #[status(503)]
    NotConfigured,
    /// The merchant granted fewer permissions than OpenCash asks.
    #[error("Mollie granted fewer permissions than OpenCash asks")]
    #[status(422)]
    MissingScope,
    /// Mollie gave no usable answer.
    #[error(transparent)]
    #[status(502)]
    Mollie(#[from] MollieError),
}

/// The Mollie organisation as it is stored encrypted.
#[derive(Serialize, Deserialize)]
struct StoredOrganization {
    id: String,
    name: String,
}

impl MollieConnection {
    /// Returns the Mollie connection of `vereniging`, if it has one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Stores the tokens Mollie issued to `actor`'s vereniging, or replaces those of an earlier
    /// connection, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, [`MollieConnectionError::MissingScope`]
    /// when the merchant granted less than [`mollie::SCOPES`], a [`KeyError`] and the database's
    /// error.
    pub async fn connect(
        actor: &User,
        tokens: &Tokens,
        organization: &Organization,
        source: &str,
    ) -> laravel::Result<Self> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let granted: Vec<&str> = tokens.scope.split_whitespace().collect();
        if !mollie::SCOPES.split(' ').all(|scope| granted.contains(&scope)) {
            return Err(MollieConnectionError::MissingScope.into());
        }
        let vereniging = actor.vereniging_id;
        let stored = serde_json::to_vec(&StoredOrganization {
            id: organization.id.clone(),
            name: organization.name.clone(),
        })?;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?;
        let connection = match existing {
            Some(mut existing) => {
                let id = existing.id;
                update!(existing {
                    refresh_token: seal(vereniging, id, "refresh_token", tokens.refresh_token.as_bytes()).await?,
                    organization: seal(vereniging, id, "organization", &stored).await?,
                    connected_by: actor.id,
                    connected_at: laravel::now().timestamp(),
                })
                .await?;
                existing
            }
            None => {
                // The id comes first, because it is bound into the ciphertext.
                let id = db::query!("SELECT nextval('mollie_connections_id_seq')")
                    .scalar::<i64>()
                    .await?
                    .or_abort(500)?;
                // NOTE: owner rule of 2026-12-19 (#934): a default the penningmeester may change
                // instead of a step to confirm, so the pull starts at once from the proposed day.
                let saldo: Vec<AccountId> = Account::bookable(vereniging, today()?)
                    .await?
                    .into_iter()
                    .filter(|account| account.rgs_code.starts_with("BVorTusTon"))
                    .map(|account| account.id)
                    .collect();
                let created = create!(MollieConnection {
                    id,
                    vereniging_id: vereniging,
                    refresh_token: seal(vereniging, id, "refresh_token", tokens.refresh_token.as_bytes()).await?,
                    organization: seal(vereniging, id, "organization", &stored).await?,
                    connected_by: actor.id,
                    pull_from: Some(Self::proposed_start(vereniging).await?),
                    account_id: match saldo[..] {
                        [only] => Some(only),
                        _ => None,
                    },
                })
                .await?;
                AuditRecord::write(Some(actor.id), AuditAction::MollieStartChosen, id, Some(source)).await?;
                created
            }
        };
        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieConnected,
            connection.id,
            Some(source),
        )
        .await?;

        Ok(connection)
    }

    /// Revokes the connection of `actor`'s vereniging at Mollie and removes it, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, a `404` without a connection, and the
    /// errors of [`Self::end`].
    pub async fn disconnect(actor: &User, source: &str) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let connection = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;

        connection.end(Some(actor.id), source).await
    }

    /// Revokes and removes the connection of `vereniging`, if it has one, with no person acting:
    /// for a vereniging that leaves OpenCash, before its key goes, or that falls dormant.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::end`].
    pub async fn end_unattended(vereniging: VerenigingId, source: &str) -> laravel::Result<()> {
        match Self::of(vereniging).await? {
            Some(connection) => connection.end(None, source).await,
            None => Ok(()),
        }
    }

    /// Removes the webhook subscription and revokes the refresh token at Mollie, then removes the
    /// connection with an audit record.
    ///
    /// # Errors
    ///
    /// Returns [`MollieConnectionError::NotConfigured`] without a Mollie app, a
    /// [`MollieConnectionError::Mollie`] when Mollie cannot be reached, a [`KeyError`] and the
    /// database's error; the connection stays then, so a retry revokes it.
    async fn end(mut self, actor: Option<UserId>, source: &str) -> laravel::Result<()> {
        let config = laravel::config();
        let app = config
            .section::<Mollie>()
            .app()
            .ok_or(MollieConnectionError::NotConfigured)?;
        self.unsubscribe().await?;
        let token = self.decrypt_refresh_token().await?;
        // NOTE: Mollie docs "Authentication (via OAuth)": either party may revoke; a token the
        // merchant revoked already is refused, and the connection has ended all the same.
        match mollie::revoke(app, &token).await {
            Ok(()) | Err(MollieError::Refused(_)) => {}
            Err(error) => return Err(MollieConnectionError::Mollie(error).into()),
        }
        let id = self.id;
        self.delete().await?;

        AuditRecord::write(actor, AuditAction::MollieDisconnected, id, Some(source)).await
    }

    /// Returns a fresh access token for the connection, and keeps the refresh token Mollie
    /// issues with it.
    ///
    /// # Errors
    ///
    /// Returns [`MollieConnectionError::NotConfigured`] without a Mollie app, a
    /// [`MollieConnectionError::Mollie`] when Mollie refuses or does not answer, a [`KeyError`]
    /// and the database's error.
    // NOTE: Mollie docs "Generate tokens": the refresh grant answers with a new access token,
    // valid an hour, and a refresh token, which OpenCash stores in place of the old one.
    pub async fn access(&mut self) -> laravel::Result<mollie::Access> {
        let config = laravel::config();
        let app = config
            .section::<Mollie>()
            .app()
            .ok_or(MollieConnectionError::NotConfigured)?;
        let token = self.decrypt_refresh_token().await?;
        let tokens = mollie::refresh(app, &token)
            .await
            .map_err(MollieConnectionError::Mollie)?;
        if tokens.refresh_token != token {
            let sealed = seal(
                self.vereniging_id,
                self.id,
                "refresh_token",
                tokens.refresh_token.as_bytes(),
            )
            .await?;
            update!(self { refresh_token: sealed }).await?;
        }

        Ok(mollie::Access::connected(tokens.access_token))
    }

    /// Decrypts the refresh token.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when it does not decrypt for this connection.
    pub async fn decrypt_refresh_token(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("mollie_connections", self.id, "refresh_token"),
            &self.refresh_token,
        )
        .await
    }

    /// Decrypts the name of the Mollie organisation.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when it does not decrypt for this connection.
    pub async fn organization_name(&self) -> laravel::Result<String> {
        let plain = encryption::decrypt(
            self.vereniging_id,
            &encryption::record("mollie_connections", self.id, "organization"),
            &self.organization,
        )
        .await?;
        let stored: StoredOrganization = serde_json::from_slice(&plain).map_err(|_| KeyError::Undecryptable)?;

        Ok(stored.name)
    }
}

/// The day the pull starts, and the Mollie-saldo account, as the penningmeester chooses them.
#[laravel::input]
#[validate(authenticated)]
pub struct MollieStart {
    #[validate(required.message("required"))]
    pub on: Date,
    #[validate(required.message("required"))]
    pub account: AccountId,
    /// Why a start after the proposed day is kept; required then.
    pub reason: Option<String>,
}

/// The Mollie website profile Congressus takes its payments through, or none.
#[laravel::input]
#[validate(authenticated)]
pub struct MollieCongressusProfile {
    #[validate(max_length(100).message("mollieProfile"))]
    pub profile: Option<String>,
}

/// The account the penningmeester books the opening of the Mollie-saldo against.
#[laravel::input]
#[validate(authenticated)]
pub struct MollieOpeningAccount {
    #[validate(required.message("required"))]
    pub account: AccountId,
}

/// Mollie's balance at the end of the day before the start, beside the ledger's.
#[derive(Debug)]
pub struct MollieOpening {
    /// The day the pull starts, on which the opening entry is booked.
    pub on: Date,
    /// Mollie's balance, available and pending together, in cents.
    pub mollie: i64,
    /// The Mollie-saldo account before the start, in cents, debit positive: the lines before
    /// that day and the beginbalans on it.
    pub ledger: i64,
}

impl MollieOpening {
    /// Returns what the opening entry books on the Mollie-saldo account, debit positive.
    ///
    /// # Errors
    ///
    /// Returns a `500` when the difference does not fit in cents.
    pub fn difference(&self) -> laravel::Result<i64> {
        self.mollie.checked_sub(self.ledger).or_abort(500)
    }
}

impl MollieConnection {
    /// Returns the start OpenCash proposes: the first day of the boekjaar that holds today, or
    /// the switch to OpenCash when that lies later.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a vereniging without boekjaren, and the database's error.
    // NOTE: decision of 2026-12-18 on #61: the later of the current boekjaar's start and the
    // vereniging's first OpenCash boekjaar or switch date.
    pub async fn proposed_start(vereniging: VerenigingId) -> laravel::Result<Date> {
        let current = Boekjaren::current(vereniging).await?.into_shown().starts_on;
        let switched = XafSwitch::of(vereniging).await?.map(|switch| switch.switched_on);

        Ok(switched.map_or(current, |on| on.max(current)))
    }

    /// Marks the Mollie website profile Congressus takes the payments of `actor`'s vereniging
    /// through, or clears the mark, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, a `404` without a connection, a
    /// validation error on `profile` for a profile Mollie does not list, the errors of
    /// [`Self::access`] and the database's error.
    // NOTE: owner decision of 2026-12-18 on #61: the penningmeester marks the Congressus profile
    // when connecting; Mollie OpenAPI `list-profiles` lists the organisation's profiles.
    pub async fn choose_congressus_profile(
        actor: &User,
        form: MollieCongressusProfile,
        source: &str,
    ) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let mut connection = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        let profile = form.profile.filter(|profile| !profile.is_empty());
        if let Some(profile) = &profile {
            let access = connection.access().await?;
            let known = mollie::profiles(&access)
                .await
                .map_err(MollieConnectionError::from)?
                .iter()
                .any(|known| &known.id == profile);
            if !known {
                invalid!(profile => "mollieProfile");
            }
        }
        let id = connection.id;
        let vereniging = connection.vereniging_id;
        let marking = connection.congressus_profile.is_none() && profile.is_some();
        // NOTE: owner decision of 2026-12-20 on #1171: a payment through the profile books on
        // Debiteuren only, so marking turns the lowest-numbered Debiteuren on when none is.
        if profile.is_some() {
            let debiteuren = db::query!(
                "SELECT id, enabled FROM accounts
                  WHERE vereniging_id = {vereniging} AND rgs_code = 'BVorDebHad'
                  ORDER BY enabled DESC, number LIMIT 1"
            )
            .select_as::<(i64, bool)>()
            .await?;
            match debiteuren.first() {
                None => invalid!(profile => "mollieProfileDebiteuren"),
                Some(&(account, false)) => {
                    db::query!(
                        "UPDATE accounts SET enabled = true WHERE vereniging_id = {vereniging} AND id = {account}"
                    )
                    .statement()
                    .await?;
                    AuditRecord::write(Some(actor.id), AuditAction::AccountChanged, account, Some(source)).await?;
                }
                Some(_) => {}
            }
        }
        update!(connection {
            congressus_profile: profile
        })
        .await?;
        // NOTE: #1170: a Mollie payment from before the mark was booked like any other, not on
        // Debiteuren without a relatie, so only what Congressus reports after it moves (#1120).
        if marking {
            db::query!(
                "UPDATE congressus_invoices SET mollie_settled = mollie_paid
                  WHERE vereniging_id = {vereniging} AND mollie_settled <> mollie_paid"
            )
            .statement()
            .await?;
        }

        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieCongressusProfileChosen,
            id,
            Some(source),
        )
        .await
    }

    /// Changes the day the pull of `actor`'s vereniging reads back to and its Mollie-saldo
    /// account while nothing of Mollie is booked, with an audit record. A new day drops what the
    /// pull read, so the next pull reads again from it.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, a `404` without a connection, a
    /// validation error on `on` once something of Mollie is booked, for a day after today, before the
    /// vereniging's first day in OpenCash or outside an open boekjaar, on `account` for an
    /// account that is no enabled Tussenrekening ontvangsten, on `reason` for a start after the
    /// proposed day without one, a [`KeyError`] and the database's error.
    // NOTE: decision of 2026-12-18 on #61: a later start counts the payments before it outside
    // OpenCash, or twice if they were booked by hand, so it asks why (people decide).
    pub async fn choose_start(actor: &User, form: MollieStart, source: &str) -> laravel::Result<Self> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut connection = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        if connection.booked().await? {
            invalid!(on => "mollieStartBooked");
        }
        let today = today()?;
        if form.on > today {
            invalid!(on => "mollieStartFuture");
        }
        let first = Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging))
            .order_by(Boekjaar::starts_on)
            .first()
            .await?
            .or_abort(404)?
            .starts_on;
        let first = match XafSwitch::of(vereniging).await? {
            Some(switch) => switch.switched_on.max(first),
            None => first,
        };
        if form.on < first {
            invalid!(on => "mollieStartBeforeOpenCash");
        }
        let open = Boekjaar::query()
            .filter(
                Boekjaar::vereniging_id.eq(vereniging)
                    & Boekjaar::starts_on.le(form.on)
                    & Boekjaar::ends_on.ge(form.on)
                    & Boekjaar::state.eq(BoekjaarState::Open),
            )
            .exists()
            .await?;
        if !open {
            invalid!(on => "mollieStartClosed");
        }
        let ledger = Account::bookable(vereniging, today)
            .await?
            .into_iter()
            .any(|account| account.id == form.account && account.rgs_code.starts_with("BVorTusTon"));
        if !ledger {
            invalid!(account => "mollieLedger");
        }
        let later = form.on > Self::proposed_start(vereniging).await?;
        let reason = match form
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|reason| !reason.is_empty())
        {
            Some(reason) if later => Some(seal(vereniging, connection.id, "start_reason", reason.as_bytes()).await?),
            None if later => invalid!(reason => "mollieStartReason"),
            _ => None,
        };
        let moved = connection.pull_from != Some(form.on);
        if moved {
            MollieTransaction::query()
                .filter(MollieTransaction::vereniging_id.eq(vereniging))
                .delete()
                .await?;
            MollieSettlement::query()
                .filter(MollieSettlement::vereniging_id.eq(vereniging))
                .delete()
                .await?;
            MollieInvoice::query()
                .filter(MollieInvoice::vereniging_id.eq(vereniging))
                .delete()
                .await?;
        }
        let pulled_until = if moved { None } else { connection.pulled_until.take() };
        update!(connection {
            pull_from: Some(form.on),
            account_id: Some(form.account),
            start_reason: reason,
            opening_agreed_at: None,
            pulled_until,
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieStartChosen,
            connection.id,
            Some(source),
        )
        .await?;

        Ok(connection)
    }

    /// Returns whether anything the pull read is booked or marked handled, or the opening entry
    /// is posted; from then on the start stays as it is.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn booked(&self) -> laravel::Result<bool> {
        let vereniging = self.vereniging_id;
        Ok(self.opening_entry_id.is_some()
            || MollieTransaction::query()
                .filter(
                    MollieTransaction::vereniging_id.eq(vereniging)
                        & (MollieTransaction::journal_entry_id.is_not_null()
                            | MollieTransaction::handled_at.is_not_null()),
                )
                .exists()
                .await?
            || MollieSettlement::query()
                .filter(MollieSettlement::vereniging_id.eq(vereniging) & MollieSettlement::booked_at.is_not_null())
                .exists()
                .await?
            || MollieInvoice::query()
                .filter(MollieInvoice::vereniging_id.eq(vereniging) & MollieInvoice::booked_at.is_not_null())
                .exists()
                .await?)
    }

    /// Reads Mollie's balance at the start and the Mollie-saldo account's, while no opening
    /// entry is posted; `None` before the start is chosen, after the entry, or once the boekjaar
    /// of the start is no longer open.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::access`], a [`MollieConnectionError::Mollie`] when the
    /// report cannot be read, and the database's error.
    pub async fn opening(&mut self) -> laravel::Result<Option<MollieOpening>> {
        let (Some(on), Some(account), None, None) = (
            self.pull_from,
            self.account_id,
            self.opening_entry_id,
            self.opening_agreed_at,
        ) else {
            return Ok(None);
        };
        let open = Boekjaar::query()
            .filter(
                Boekjaar::vereniging_id.eq(self.vereniging_id)
                    & Boekjaar::starts_on.le(on)
                    & Boekjaar::ends_on.ge(on)
                    & Boekjaar::state.eq(BoekjaarState::Open),
            )
            .exists()
            .await?;
        if !open {
            return Ok(None);
        }
        let access = self.access().await?;
        let mollie = mollie::balance_report(&access, on)
            .await
            .and_then(|report| report.opening_cents())
            .map_err(MollieConnectionError::Mollie)?;
        let ledger = db::query!(
            "SELECT coalesce(sum(amount), 0)::bigint FROM ledger_lines
              WHERE vereniging_id = {self.vereniging_id} AND account_id = {account}
                AND (booked_on < {on} OR (booked_on = {on} AND opening))"
        )
        .scalar::<i64>()
        .await?
        .or_abort(500)?;

        Ok(Some(MollieOpening { on, mollie, ledger }))
    }

    /// Records that Mollie's balance at the start agreed with the books, so the opening is
    /// settled and Mollie is no longer asked for it, with an audit record.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, and the database's error.
    pub async fn settle_opening(&mut self, actor: &User, source: &str) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let id = self.id;
        update!(self {
            opening_agreed_at: Some(laravel::now().timestamp())
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::MollieOpeningAgreed, id, Some(source)).await
    }

    /// Posts the entry that brings the Mollie-saldo account to Mollie's balance at the start,
    /// against `form.account`, once, with the audit record of the entry and of the connection.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect Mollie, a `404` without a connection whose
    /// start is chosen, a validation error on `account` once the entry is posted, when the
    /// balances agree, or for the Mollie-saldo account itself or one that is not enabled, the
    /// errors of [`Self::opening`] and of [`JournalEntry::post`].
    // NOTE: decision of 2026-12-18 on #61: OpenCash proposes the balance of the day before from
    // the balance report; only the difference with the ledger is booked, so nothing counts twice.
    pub async fn post_opening(
        actor: &User,
        form: MollieOpeningAccount,
        description: String,
        source: &str,
    ) -> laravel::Result<JournalEntry> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut connection = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        let mollie_account = connection.account_id.or_abort(404)?;
        if connection.opening_entry_id.is_some() {
            invalid!(account => "mollieOpeningPosted");
        }
        if connection.opening_agreed_at.is_some() {
            invalid!(account => "mollieOpeningNone");
        }
        let counter = Account::bookable(vereniging, today()?)
            .await?
            .into_iter()
            .any(|account| account.id == form.account && account.enabled);
        if !counter || form.account == mollie_account {
            invalid!(account => "mollieOpeningAccount");
        }
        let opening = connection.opening().await?.or_abort(404)?;
        let difference = opening.difference()?;
        if difference == 0 {
            invalid!(account => "mollieOpeningNone");
        }
        let side = if difference > 0 { Side::Debit } else { Side::Credit };
        let amount = Amount::new(difference.checked_abs().or_abort(500)?)
            .ok()
            .or_abort(500)?;
        let line = |account, side| NewLine {
            account,
            booking: Signed::new(side, amount),
            kostenplaats: None,
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        };
        let lines = vec![line(mollie_account, side), line(form.account, side.opposite())];
        let entry = JournalEntry::post(actor, source, NewEntry::new(opening.on, description, lines)?).await?;
        update!(connection {
            opening_entry_id: Some(entry.id)
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::MollieOpeningPosted,
            connection.id,
            Some(source),
        )
        .await?;

        Ok(entry)
    }
}

pub(super) async fn seal(vereniging: VerenigingId, id: i64, field: &str, plaintext: &[u8]) -> laravel::Result<Vec<u8>> {
    encryption::encrypt(
        vereniging,
        &encryption::record("mollie_connections", id, field),
        plaintext,
    )
    .await
}
