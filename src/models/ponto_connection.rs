// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::encryption;
use crate::models::{
    Account, AccountId, AuditAction, AuditRecord, BankAccount, BankAccountId, IntegrationPolicy, NewAccount, User,
    UserId, VerenigingId, today, typed_iban,
};
use crate::ponto::{self, PontoClient, PontoError, Tokens, UserInfo};
use opencash_bank::Iban;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};

/// The source an audit record names for what Ponto's list registers.
const SOURCE: &str = "ponto";

/// The vereniging's Ponto Connect integration, through which OpenCash reads its bank accounts
/// (`docs/ARCHITECTURE.md` 5.2). A vereniging has at most one, and an organisation of Ponto serves
/// one vereniging.
#[model(table = "ponto_connections")]
pub struct PontoConnection {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// The organisation in Ponto, readable so the integration ends without a token.
    pub organization_id: Uuid,
    /// Encrypted as record `ponto_connections/<id>/refresh_token`; never shown or logged.
    pub refresh_token: Vec<u8>,
    /// Encrypted as record `ponto_connections/<id>/organization_name`.
    pub organization_name: Vec<u8>,
    pub connected_by: UserId,
    #[default]
    pub connected_at: Timestamp,
    /// When OpenCash last read every account through.
    #[default]
    pub read_at: Option<Timestamp>,
    /// How the last read ended; none before the first.
    #[default]
    pub read_outcome: Option<ReadOutcome>,
    /// The end of the bank's consent the penningmeester was mailed about.
    #[default]
    pub consent_mailed_for: Option<Timestamp>,
}

/// How the last read of a vereniging through Ponto ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReadOutcome {
    /// Every linked account was read.
    Read,
    /// Ponto refused the refresh token: the integration was revoked or lay unused for 90 days.
    RefusedToken,
    /// Ponto blocked the organisation, often for an unpaid invoice.
    Blocked,
    /// Ponto did not answer.
    Unreachable,
    /// Ponto answered in a form OpenCash does not read.
    Unreadable,
    /// Ponto gave a transaction in another currency than the euro.
    ForeignCurrency,
    /// Ponto refused a call of the read.
    Refused,
}

impl ReadOutcome {
    /// The outcome of a read that `error` ended, given how the read before it ended: a blocked
    /// organisation stays blocked until a read goes through, and a server error of Ponto counts as
    /// Ponto not answering.
    #[must_use]
    pub fn of(error: &PontoError, before: Option<Self>) -> Option<Self> {
        match error {
            PontoError::NotConfigured | PontoError::Unsigned(_) => None,
            error if error.grant_refused() => Some(Self::RefusedToken),
            _ if before == Some(Self::Blocked) => Some(Self::Blocked),
            PontoError::Refused { status, .. } if *status < 500 => Some(Self::Refused),
            PontoError::Refused { .. } | PontoError::Unreachable(_) | PontoError::Slow(_) => Some(Self::Unreachable),
            PontoError::Unreadable(_) => Some(Self::Unreadable),
            PontoError::ForeignCurrency => Some(Self::ForeignCurrency),
        }
    }
}

/// An account in the integration's scope, linked to the registered bank account of its IBAN.
#[model(table = "ponto_accounts")]
pub struct PontoAccount {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub ponto_connection_id: i64,
    pub ponto_account_id: Uuid,
    /// `IBAN`, or Ponto's name for another kind of reference.
    pub reference_type: String,
    /// The IBAN of an IBAN account, encrypted as record `ponto_accounts/<id>/iban`.
    #[default]
    pub iban: Option<Vec<u8>>,
    pub currency: String,
    /// The registered bank account with the same IBAN, for a euro account the vereniging registered.
    #[default]
    pub bank_account_id: Option<BankAccountId>,
    /// When the bank's consent ends, as Ponto expects it.
    #[default]
    pub authorization_expires_at: Option<Timestamp>,
    #[default]
    pub deprecated: bool,
    /// The first day OpenCash reads, set when the account links to a bank account.
    #[default]
    pub starts_on: Option<Date>,
    /// Ponto's booked balance in cents, credit positive, and when Ponto took it from the bank.
    #[default]
    pub current_balance_cents: Option<Cents>,
    #[default]
    pub balance_at: Option<Timestamp>,
}

/// The first day OpenCash reads a Ponto account.
#[laravel::input]
#[validate(authenticated)]
pub struct PontoStart {
    #[validate(required.message("required"))]
    pub starts_on: Date,
}

/// Why linking or unlinking Ponto did not happen.
#[derive(Debug, thiserror::Error, Status)]
pub enum PontoConnectionError {
    /// This server has no Ponto Connect application.
    #[error("this server has no Ponto Connect application")]
    #[status(503)]
    NotConfigured,
    /// Ponto granted less than OpenCash asks.
    #[error("Ponto granted fewer scopes than OpenCash asks")]
    #[status(422)]
    MissingScope,
    /// The Ponto organisation is linked to another vereniging.
    #[error("the Ponto organisation is linked to another vereniging")]
    #[status(409)]
    Taken,
    /// Ponto gave no usable answer.
    #[error(transparent)]
    #[status(502)]
    Ponto(#[from] PontoError),
}

impl PontoConnection {
    /// Whether Ponto refused the refresh token, so only linking Ponto again lets OpenCash read.
    #[must_use]
    pub fn reauthorize(&self) -> bool {
        self.read_outcome == Some(ReadOutcome::RefusedToken)
    }

    /// Returns the Ponto connection of `vereniging`, if it has one.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::vereniging_id.eq(vereniging)).first().await
    }

    /// Stores the integration Ponto granted to `actor`'s vereniging and the accounts in its scope,
    /// with an audit record. The same organisation linked again keeps its accounts and their first
    /// days; another one replaces the earlier integration.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, [`PontoConnectionError::MissingScope`]
    /// when Ponto granted less than [`ponto::SCOPES`], [`PontoConnectionError::Taken`] for an
    /// organisation another vereniging linked, a [`encryption::KeyError`] and the database's error.
    // NOTE: Ponto Connect v2 services, "Recording Relevant Information": the organisation id (`sub`
    // at user info) is recorded right after the authorization.
    pub async fn connect(
        actor: &User,
        ponto: &PontoClient,
        tokens: &Tokens,
        organization: &UserInfo,
        accounts: &[ponto::Account],
        source: &str,
    ) -> laravel::Result<Self> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let granted: Vec<&str> = tokens.scope.split_whitespace().collect();
        if !ponto::SCOPES.split(' ').all(|scope| granted.contains(&scope)) {
            return Err(PontoConnectionError::MissingScope.into());
        }
        let refresh_token = tokens
            .refresh_token
            .as_deref()
            .ok_or(PontoConnectionError::Ponto(PontoError::Unreadable("refresh token")))?;
        let organization_id =
            Uuid::parse_str(&organization.sub).map_err(|_| PontoError::Unreadable("organisation id"))?;
        let vereniging = actor.vereniging_id;
        let existing = Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .lock_for_update()
            .first()
            .await?;
        // The same organisation linked again (a renewed consent) keeps its accounts and their first
        // days; another organisation's integration ends at Ponto first, so Ponto stops billing it.
        let existing = match existing {
            Some(existing) if existing.organization_id == organization_id => Some(existing),
            Some(existing) => {
                existing.end(Some(actor.id), ponto, source).await?;
                None
            }
            None => None,
        };
        // The id comes first, because it is bound into the ciphertext.
        let id = match &existing {
            Some(connection) => connection.id,
            None => db::query!("SELECT nextval('ponto_connections_id_seq')")
                .scalar::<i64>()
                .await?
                .or_abort(500)?,
        };
        let refresh_token = encryption::encrypt(
            vereniging,
            &encryption::record("ponto_connections", id, "refresh_token"),
            refresh_token.as_bytes(),
        )
        .await?;
        let organization_name = encryption::encrypt(
            vereniging,
            &encryption::record("ponto_connections", id, "organization_name"),
            organization.name.as_bytes(),
        )
        .await?;
        if let Some(mut connection) = existing {
            update!(connection {
                refresh_token,
                organization_name,
                read_outcome: None,
            })
            .await?;
            PontoAccount::sync(&connection, accounts).await?;
            AuditRecord::write(Some(actor.id), AuditAction::PontoConnected, id, Some(source)).await?;
            return Ok(connection);
        }
        // A savepoint, so a refused insert leaves the request's transaction usable.
        let created = db::transaction(async |_| {
            create!(PontoConnection {
                id,
                vereniging_id: vereniging,
                organization_id,
                refresh_token,
                organization_name,
                connected_by: actor.id,
            })
            .await
        })
        .await;
        let connection = match created {
            Err(error) if db::is_unique_violation(&error) => return Err(PontoConnectionError::Taken.into()),
            created => created?,
        };
        PontoAccount::sync(&connection, accounts).await?;
        AuditRecord::write(Some(actor.id), AuditAction::PontoConnected, connection.id, Some(source)).await?;

        Ok(connection)
    }

    /// Ends the integration of `actor`'s vereniging at Ponto and removes it with its accounts,
    /// with an audit record; the lines read from Ponto stay.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, a `404` without a connection, and
    /// the errors of [`Self::end`].
    pub async fn disconnect(actor: &User, ponto: &PontoClient, source: &str) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let connection = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;

        connection.end(Some(actor.id), ponto, source).await
    }

    /// Ends and removes the integration of `vereniging`, if it has one, with no person acting: for
    /// a vereniging that leaves OpenCash or falls dormant, so Ponto stops billing it.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::end`].
    pub async fn end_unattended(vereniging: VerenigingId, source: &str) -> laravel::Result<()> {
        let Some(connection) = Self::of(vereniging).await? else {
            return Ok(());
        };
        let ponto = laravel::resolve::<PontoClient>().await?;

        connection.end(None, &ponto, source).await
    }

    /// Ends the integration at Ponto by its organisation id, then removes the connection.
    ///
    /// # Errors
    ///
    /// Returns [`PontoConnectionError::NotConfigured`] without a Ponto application, and a
    /// [`PontoConnectionError::Ponto`] when Ponto cannot be reached or refuses for another reason
    /// than an integration that ended already; the connection stays then, so a retry ends it.
    // NOTE: Ponto Connect v2 services, "Billing": billing continues until the integration is
    // revoked; FAQ "How can I revoke an integration if my refresh token is expired?".
    async fn end(self, actor: Option<UserId>, ponto: &PontoClient, source: &str) -> laravel::Result<()> {
        match ponto.revoke_integration(&self.organization_id.to_string()).await {
            Ok(()) | Err(PontoError::Refused { status: 404, .. }) => {}
            Err(PontoError::NotConfigured) => return Err(PontoConnectionError::NotConfigured.into()),
            Err(error) => return Err(PontoConnectionError::Ponto(error).into()),
        }
        let id = self.id;
        self.delete().await?;

        AuditRecord::write(actor, AuditAction::PontoDisconnected, id, Some(source)).await
    }

    /// Decrypts the name of the Ponto organisation.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when it does not decrypt for this connection.
    pub async fn decrypt_organization_name(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("ponto_connections", self.id, "organization_name"),
            &self.organization_name,
        )
        .await
    }

    /// Decrypts the refresh token.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when it does not decrypt for this connection.
    pub async fn decrypt_refresh_token(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("ponto_connections", self.id, "refresh_token"),
            &self.refresh_token,
        )
        .await
    }
}

impl PontoAccount {
    /// Returns the accounts of `vereniging`'s integration, in the order Ponto listed them.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn of(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .order_by(Self::id.asc())
            .get()
            .await
    }

    /// Brings the accounts of `connection` in line with the integration's scope as Ponto lists it
    /// now: a new account is stored, a known one takes Ponto's state, its balance and a link to the
    /// bank account the vereniging registered since, and an account Ponto no longer lists goes. An
    /// account that links to a bank account gets its first day then.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoConnectionError::Ponto`] for an account Ponto describes in a form the
    /// reference does not, a [`encryption::KeyError`] and the database's error.
    // NOTE: Ponto Connect v2 services, "Account Information": several accounts may share one IBAN,
    // told apart by their currency; webhooks `integration.accountAdded` and `accountRevoked` change
    // the scope after the authorization.
    pub async fn sync(connection: &PontoConnection, accounts: &[ponto::Account]) -> laravel::Result<()> {
        let vereniging = connection.vereniging_id;
        let mut stored = Self::of(vereniging).await?;
        let mut listed = Vec::with_capacity(accounts.len());
        for account in accounts {
            let read = Listed::read(account)?;
            listed.push(read.id);
            let known = stored.iter().position(|row| row.ponto_account_id == read.id);
            let mut row = match known {
                Some(at) => stored.swap_remove(at),
                None => Self::store(connection, &read).await?,
            };
            let iban = row.decrypt_iban().await?.as_deref().and_then(typed_iban);
            let bank_account_id = match (iban, row.currency.as_str()) {
                (Some(iban), "EUR") => match BankAccount::by_iban(vereniging, &iban).await? {
                    Some(found) => Some(found.id),
                    None => Self::register(connection, &iban, &read).await?,
                },
                _ => None,
            };
            let starts_on = match (row.starts_on, bank_account_id) {
                (None, Some(bank)) => Some(Self::proposed_start(vereniging, bank).await?),
                (starts_on, _) => starts_on,
            };
            update!(row {
                bank_account_id,
                starts_on,
                authorization_expires_at: read.authorization_expires_at,
                deprecated: read.deprecated,
                current_balance_cents: read.current_balance_cents.map(Cents::new).transpose()?,
                balance_at: read.balance_at,
            })
            .await?;
        }
        for gone in stored {
            gone.delete().await?;
        }

        Ok(())
    }

    /// Registers a checking or savings account Ponto lists as a bank account of the vereniging, on
    /// the first free enabled ledger account of its kind, else on a new one after the bank
    /// accounts; another kind of account stays unregistered.
    // NOTE: decision of 2026-12-19 on #181 (#982): the penningmeester chose the account at Ponto, so
    // it needs no step at Bankrekeningen; Ponto Connect v2 API reference, "Account", `subtype`.
    async fn register(
        connection: &PontoConnection,
        iban: &Iban,
        read: &Listed<'_>,
    ) -> laravel::Result<Option<BankAccountId>> {
        // NOTE: RGS 3.9: BLimBanRba is the rekening-courant, BLimBanSpa the spaarrekening.
        let (rgs_code, kind) = match read.subtype {
            Some("checking") => ("BLimBanRba", "Bank"),
            Some("savings") => ("BLimBanSpa", "Spaarrekening"),
            _ => return Ok(None),
        };
        let vereniging = connection.vereniging_id;
        let free = db::query!(
            "SELECT a.id FROM accounts a
              WHERE a.vereniging_id = {vereniging} AND a.rgs_code = {rgs_code} AND a.enabled
                AND NOT EXISTS (SELECT 1 FROM bank_accounts b WHERE b.vereniging_id = {vereniging} AND b.account_id = a.id)
              ORDER BY a.number LIMIT 1"
        )
        .scalar::<AccountId>()
        .await?;
        let account = match free {
            Some(id) => id,
            None => {
                let name = read
                    .description
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(kind);
                let new = NewAccount {
                    number: Account::next_bank_number(vereniging).await?,
                    name: name.to_owned(),
                    name_en: name.to_owned(),
                    rgs_code: rgs_code.to_owned(),
                    kostenplaats_id: None,
                };
                Account::insert_new(vereniging, connection.connected_by, new, Some(SOURCE))
                    .await?
                    .id
            }
        };
        let bank = BankAccount::declare(vereniging, account, iban, connection.connected_by, Some(SOURCE)).await?;

        Ok(Some(bank.id))
    }

    /// Stores an account Ponto listed, unlinked, with its IBAN sealed; another reference is not kept.
    async fn store(connection: &PontoConnection, read: &Listed<'_>) -> laravel::Result<Self> {
        let vereniging = connection.vereniging_id;
        // The id comes first, because it is bound into the ciphertext.
        let id = db::query!("SELECT nextval('ponto_accounts_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        let sealed = match &read.iban {
            Some(iban) => Some(
                encryption::encrypt(
                    vereniging,
                    &encryption::record("ponto_accounts", id, "iban"),
                    iban.as_str().as_bytes(),
                )
                .await?,
            ),
            None => None,
        };

        create!(PontoAccount {
            id,
            vereniging_id: vereniging,
            ponto_connection_id: connection.id,
            ponto_account_id: read.id,
            reference_type: read.reference_type.to_owned(),
            iban: sealed,
            currency: read.currency.to_owned(),
        })
        .await
    }

    /// Returns the first day OpenCash proposes to read bank account `bank` from: the day after the
    /// last statement uploaded for it, else the first day of the oldest open boekjaar, and never a
    /// day of a closed boekjaar.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a vereniging without boekjaren, and the database's error.
    // NOTE: decision of 2026-12-19 on #181: uploads and Ponto meet without overlap.
    pub async fn proposed_start(vereniging: VerenigingId, bank: BankAccountId) -> laravel::Result<Date> {
        let first_open = first_open_day(vereniging).await?;
        let uploaded = db::query!(
            "SELECT max(closing_on) FROM bank_statements
              WHERE vereniging_id = {vereniging} AND bank_account_id = {bank} AND source = 'upload'"
        )
        .scalar::<Option<Date>>()
        .await?
        .flatten();

        Ok(match uploaded {
            Some(last) => last.tomorrow().ok().or_abort(500)?.max(first_open),
            None => first_open,
        })
    }

    /// Moves the first day OpenCash reads account `id` to the day `form` names, with an audit
    /// record. An earlier day reads the history before it at the next read; a later day removes no
    /// stored line.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may connect integrations, a `404` for another vereniging's
    /// account or one not linked to a bank account, a validation error on `startsOn` for a day in a
    /// closed boekjaar or after today, and the database's error.
    // NOTE: decision of 2026-12-19 on #181: the start is set at link time and the penningmeester may
    // change it, never into a closed boekjaar.
    pub async fn change_start(actor: &User, id: i64, form: PontoStart, source: &str) -> laravel::Result<()> {
        actor.authorize(IntegrationPolicy::connect, ()).await?;
        let vereniging = actor.vereniging_id;
        let mut account = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id) & Self::bank_account_id.is_not_null())
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        if form.starts_on < first_open_day(vereniging).await? {
            invalid!(starts_on => "pontoStartClosed");
        }
        if form.starts_on > today()? {
            invalid!(starts_on => "pontoStartFuture");
        }
        update!(account {
            starts_on: Some(form.starts_on),
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::PontoStartChanged, id, Some(source)).await
    }

    /// Decrypts the IBAN of an IBAN account; `None` for an account with another reference.
    ///
    /// # Errors
    ///
    /// Returns a [`encryption::KeyError`] when it does not decrypt for this account.
    pub async fn decrypt_iban(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.iban else {
            return Ok(None);
        };

        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("ponto_accounts", self.id, "iban"),
            sealed,
        )
        .await
        .map(Some)
    }
}

/// An account as Ponto lists it, checked.
struct Listed<'a> {
    id: Uuid,
    reference_type: &'a str,
    /// The IBAN of an account whose reference is one.
    iban: Option<Iban>,
    currency: &'a str,
    subtype: Option<&'a str>,
    description: Option<&'a str>,
    authorization_expires_at: Option<Timestamp>,
    deprecated: bool,
    current_balance_cents: Option<i64>,
    balance_at: Option<Timestamp>,
}

impl<'a> Listed<'a> {
    // NOTE: Ponto Connect v2 API reference, "Account": `reference` is the IBAN when
    // `referenceType` is `IBAN`; another reference (a card, an e-mail address) is not kept.
    fn read(account: &'a ponto::Account) -> Result<Self, PontoConnectionError> {
        let unreadable = |what| PontoConnectionError::Ponto(PontoError::Unreadable(what));
        let attributes = &account.attributes;
        let id = Uuid::parse_str(&account.id).map_err(|_| unreadable("account id"))?;
        let reference_type = attributes.reference_type.as_str();
        if reference_type.is_empty()
            || reference_type.len() > 32
            || !reference_type.bytes().all(|byte| byte.is_ascii_alphabetic())
        {
            return Err(unreadable("referenceType"));
        }
        let currency = attributes.currency.as_str();
        if currency.len() != 3 || !currency.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(unreadable("currency"));
        }
        let timestamp = |at: &Option<String>, what| {
            at.as_deref()
                .map(|at| at.parse::<Timestamp>().map_err(|_| unreadable(what)))
                .transpose()
        };

        Ok(Self {
            id,
            reference_type,
            iban: (reference_type == "IBAN")
                .then(|| typed_iban(&attributes.reference))
                .flatten(),
            currency,
            subtype: attributes.subtype.as_deref(),
            description: attributes.description.as_deref(),
            authorization_expires_at: timestamp(
                &attributes.authorization_expiration_expected_at,
                "authorizationExpirationExpectedAt",
            )?,
            deprecated: attributes.deprecated,
            current_balance_cents: attributes
                .current_balance
                .as_deref()
                .map(|balance| ponto::cents(balance, "currentBalance"))
                .transpose()?,
            balance_at: timestamp(&account.meta.synchronized_at, "synchronizedAt")?,
        })
    }
}

/// Returns the first day of `vereniging`'s books outside a closed boekjaar.
async fn first_open_day(vereniging: VerenigingId) -> laravel::Result<Date> {
    let first_open = db::query!(
        "SELECT min(starts_on) FROM boekjaren WHERE vereniging_id = {vereniging} AND state = 'open'
            AND starts_on > coalesce((SELECT max(ends_on) FROM boekjaren
                                       WHERE vereniging_id = {vereniging} AND state <> 'open'), '-infinity')"
    )
    .scalar::<Option<Date>>()
    .await?
    .flatten();

    first_open.or_abort(404)
}
