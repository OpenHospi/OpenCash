// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::policy;
use laravel::db::{self, Json};
use laravel::errors::Status;
use laravel::mail::{self, Address, PendingMail, Recipients};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{Account, Boekjaar, Invitation, Length, Offer, Person, Role, RoleKind, StartItem, User, UserId, today};
use crate::encryption;
use crate::models::Locale;

super::id! {
    /// Identifies a vereniging.
    VerenigingId
}

super::id! {
    /// Identifies a kostenplaats.
    KostenplaatsId
}

/// Where a vereniging stands with the OpenCash team, which the server enforces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VerenigingStatus {
    /// Waits for the review: everything inside works, and invitations to the bestuur roles may
    /// leave.
    Pending,
    Active,
    Rejected,
    Suspended,
}

/// Why a vereniging refuses every change while everything stays readable and the export downloads.
// NOTE: verwerkersovereenkomst art. 15 lid 4 and lid 8, art. 17 lid 3. A rejection sets the end date
// to yesterday, so a rejected vereniging has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Status)]
pub enum ReadOnly {
    #[error("the vereniging left OpenCash and reads only")]
    #[status(403)]
    Left,
    #[error("the stichting suspended the vereniging, so it reads only")]
    #[status(403)]
    Suspended,
}

/// A mail OpenCash sends for a vereniging, by what it is for.
///
/// A mail a pending vereniging does not send names the vereniging, so no path can send it
/// without the check of [`MailKind::to`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailKind {
    Invitation,
    SignupCode,
    RecoveryCode,
    EmailConfirmation,
    UnknownDevice,
    FailedSecondFactor,
    PasskeyChanged,
    HardwareKeyRequired,
    TeamSignupNotice,
    TeamAnswerNotice,
    DecisionNotice,
    TeamKvkExtractNotice,
    TeamTakeoverNotice,
    TakeoverRequested,
    TakeoverObjected,
    AgreementConfirmed,
    AdminNotice,
    Dormancy,
    RetentionNotice,
    LeavingSet,
    LeavingWithdrawn,
    DeletionConfirmed,
    DeclaratieSubmitted(VerenigingId),
    BoekjaarReopened(VerenigingId),
    PontoConsent(VerenigingId),
    McpSwitched(VerenigingId),
    VerenigingDetailsChanged(VerenigingId),
}

impl MailKind {
    /// Returns the vereniging whose review holds this mail back.
    // NOTE: docs/ARCHITECTURE.md 4.3 (#558): a pending vereniging reaches no third party; it sends
    // the invitation, the codes, security notices and the warnings before its data is deleted.
    // The team's notices carry what verwerkersovereenkomst artikel 12 and 19 oblige OpenCash to
    // tell every vereniging, pending or not.
    const fn held_for(self) -> Option<VerenigingId> {
        match self {
            Self::Invitation
            | Self::SignupCode
            | Self::RecoveryCode
            | Self::EmailConfirmation
            | Self::UnknownDevice
            | Self::FailedSecondFactor
            | Self::PasskeyChanged
            | Self::HardwareKeyRequired
            | Self::TeamSignupNotice
            | Self::TeamAnswerNotice
            | Self::DecisionNotice
            | Self::TeamKvkExtractNotice
            | Self::TeamTakeoverNotice
            | Self::TakeoverRequested
            | Self::TakeoverObjected
            | Self::AgreementConfirmed
            | Self::AdminNotice
            | Self::Dormancy
            | Self::RetentionNotice
            | Self::LeavingSet
            | Self::LeavingWithdrawn
            | Self::DeletionConfirmed => None,
            Self::DeclaratieSubmitted(vereniging)
            | Self::BoekjaarReopened(vereniging)
            | Self::PontoConsent(vereniging)
            | Self::McpSwitched(vereniging)
            | Self::VerenigingDetailsChanged(vereniging) => Some(vereniging),
        }
    }

    /// Starts this mail to `recipients`, or returns `None` while its vereniging may not send it.
    ///
    /// Every mail of OpenCash starts here.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn to(self, recipients: impl Recipients) -> laravel::Result<Option<PendingMail>> {
        if let Some(id) = self.held_for() {
            let status = id
                .scope(async || Ok(Vereniging::find_or_fail(id).await?.status))
                .await?;
            if status == VerenigingStatus::Pending {
                return Ok(None);
            }
        }
        Ok(Some(mail::to(recipients)))
    }
}

/// A vereniging: the tenant every other row belongs to.
#[model(table = "verenigingen")]
pub struct Vereniging {
    pub id: VerenigingId,
    pub name: String,
    #[default]
    pub status: VerenigingStatus,
    /// Whether it owes vpb for an onderneming it runs.
    #[default]
    pub vpb_plichtig: bool,
    /// Whether it keeps stock, which shows the voorraad accounts.
    #[default]
    pub voorraad: bool,
    /// Whether it sells study books, which shows the boekverkoop accounts.
    #[default]
    pub boekverkoop: bool,
    /// The last day everything works for a vereniging that leaves OpenCash.
    #[default]
    pub leaves_on: Option<Date>,
    /// The day the vereffening of a dissolved vereniging ended.
    #[default]
    pub liquidation_ended_on: Option<Date>,
    /// The day the OpenCash team recorded that end.
    #[default]
    pub liquidation_recorded_on: Option<Date>,
    /// Whether MCP clients may connect: the MCP-koppeling, off by default.
    #[default]
    pub mcp_enabled: bool,
    /// The number of digits of every account number, 4 to 6.
    #[default]
    pub account_number_length: i16,
    /// The KvK number, which one administration holds at most.
    #[default]
    pub kvk_number: Option<String>,
    /// The address of the bestuur the signup gave, such as `bestuur@`, encrypted under the
    /// vereniging's key as record `verenigingen/<id>/role_address`.
    #[default]
    pub role_address: Option<Vec<u8>>,
    /// The btw-id, encrypted under the vereniging's key as record `verenigingen/<id>/btw_id`.
    #[default]
    pub btw_id: Option<Vec<u8>>,
    /// The grondslagen of the toelichting the penningmeester wrote, encrypted under the
    /// vereniging's key as record `verenigingen/<id>/grondslagen`.
    #[default]
    pub grondslagen: Option<Vec<u8>>,
    /// The omzetbelastingnummer, encrypted under the vereniging's key as record
    /// `verenigingen/<id>/omzetbelastingnummer`.
    #[default]
    pub omzetbelastingnummer: Option<Vec<u8>>,
    /// The items of the "Aan de slag" list the penningmeester skipped.
    #[default]
    pub skipped_start_items: Json<Vec<StartItem>>,
    /// The last day a role holder signed in, from which the dormancy counts.
    #[default]
    pub role_signed_in_on: Date,
}

/// Someone a notice of the vereniging goes to: a role holder in their own language, or the role
/// address of the signup in the default one.
#[derive(Debug, Clone)]
pub struct NoticeRecipient {
    /// The role holder, or `None` for the role address.
    pub user: Option<UserId>,
    pub address: Address,
    pub locale: Locale,
}

impl Vereniging {
    /// Returns the current holders of `roles` in this vereniging and its role address, each with
    /// the language to write in. Runs inside the vereniging's scope.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or the decryption's error of a person or the role address.
    pub async fn notice_recipients(&self, roles: &[RoleKind]) -> laravel::Result<Vec<NoticeRecipient>> {
        let users = Role::holders(self.id, roles).await?;
        let mut recipients = Vec::with_capacity(users.len() + 1);
        for user in &users {
            recipients.push(NoticeRecipient {
                user: Some(user.id),
                address: (&user.person().await?).into(),
                locale: user.language().await?,
            });
        }
        // NOTE: docs/ARCHITECTURE.md 4.3 and verwerkersovereenkomst artikel 12 and 19: the role
        // address of the signup hears every notice too.
        if let Some(email) = self.decrypt_role_address().await? {
            recipients.push(NoticeRecipient {
                user: None,
                address: Address::new(email),
                locale: Locale::default(),
            });
        }

        Ok(recipients)
    }

    /// Takes the id of a new vereniging, which comes first because its rows are written inside it.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn next_id() -> laravel::Result<VerenigingId> {
        db::query!("SELECT nextval('verenigingen_id_seq')")
            .scalar::<VerenigingId>()
            .await?
            .or_abort(500)
    }

    /// Founds vereniging `id`, which must be the current one and whose Transit key
    /// [`encryption::create_key`] made: its data key, the account of its first
    /// penningmeester with the invitation that makes them penningmeester, its first boekjaar, the
    /// default chart of accounts and its kostenplaats Algemeen. `source` names the command or
    /// seeder in the audit record. Returns the penningmeester.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a key error when the data key cannot be made.
    pub async fn found(
        id: VerenigingId,
        name: String,
        penningmeester: &Person,
        boekjaar_start: Date,
        length: Length,
        source: &str,
    ) -> laravel::Result<User> {
        // NOTE: docs/ARCHITECTURE.md 4.3: the OpenCash team reviews a vereniging; only the team runs
        // the command and the seeder that found one here, so it starts active.
        create!(Self {
            id,
            name,
            status: VerenigingStatus::Active
        })
        .await?;
        encryption::store_data_key(id).await?;
        let user = User::register(id, &penningmeester.name, &penningmeester.email).await?;
        Self::furnish(&user, boekjaar_start, length, source).await?;

        Ok(user)
    }

    /// Gives the new current vereniging of `penningmeester` its first boekjaar, the default chart
    /// of accounts, its kostenplaats Algemeen and the invitation that makes the user penningmeester.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a key error when a name cannot be encrypted.
    pub(crate) async fn furnish(
        penningmeester: &User,
        boekjaar_start: Date,
        length: Length,
        source: &str,
    ) -> laravel::Result<()> {
        let id = penningmeester.vereniging_id;
        Boekjaar::open_first(boekjaar_start, length).await?;
        Account::create_default(id).await?;
        Kostenplaats::add_standard(id).await?;
        Invitation::from_console(penningmeester, Offer::Penningmeester, source).await?;

        Ok(())
    }
}

/// A kostenplaats (cost centre) of a vereniging.
#[model(table = "kostenplaatsen")]
pub struct Kostenplaats {
    pub id: KostenplaatsId,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Three digits, unique in the vereniging; the penningmeester may renumber.
    pub number: i32,
    /// Encrypted under the vereniging's key, as record `kostenplaatsen/<id>/name`; a kostenplaats
    /// is found by its number.
    pub name: Vec<u8>,
    /// Whether the booking selects offer it; reports show it either way. Algemeen stays active.
    #[default]
    pub active: bool,
    /// Whether this is Algemeen, the kostenplaats of a result line that names none.
    #[default]
    pub standard: bool,
    /// Whether the overview shows it as a commissie; it grants no role, access or right.
    #[default]
    pub is_commissie: bool,
}

impl Kostenplaats {
    /// Creates a kostenplaats of `vereniging` with its name encrypted, without a policy check or an
    /// audit record; a user adds one with [`Kostenplaats::add`].
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the data key cannot be unwrapped, and the database's refusal of
    /// a number that is taken or not three digits.
    pub async fn seed(vereniging: VerenigingId, number: i32, name: &str) -> laravel::Result<Self> {
        let id = next_id().await?;
        create!(Self {
            id,
            vereniging_id: vereniging,
            number,
            name: encryption::encrypt(
                vereniging,
                &encryption::record("kostenplaatsen", id, "name"),
                name.as_bytes()
            )
            .await?,
        })
        .await
    }

    /// Creates Algemeen, the standard kostenplaats of `vereniging`, with number 100.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Kostenplaats::seed`], and the database's refusal of a second
    /// standard kostenplaats.
    pub async fn add_standard(vereniging: VerenigingId) -> laravel::Result<Self> {
        let id = next_id().await?;
        create!(Self {
            id,
            vereniging_id: vereniging,
            number: 100,
            name: encryption::encrypt(
                vereniging,
                &encryption::record("kostenplaatsen", id, "name"),
                b"Algemeen"
            )
            .await?,
            standard: true,
        })
        .await
    }

    /// Decrypts the name.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt for this kostenplaats.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("kostenplaatsen", self.id, "name"),
            &self.name,
        )
        .await
    }
}

// The id comes first, because it is bound into the ciphertext.
async fn next_id() -> laravel::Result<KostenplaatsId> {
    db::query!("SELECT nextval('kostenplaatsen_id_seq')")
        .scalar::<KostenplaatsId>()
        .await?
        .or_abort(500)
}

impl VerenigingId {
    /// Returns why nothing changes in the vereniging today, or `None` while it takes changes. The
    /// web routes, the MCP write tools and a database trigger all keep to it.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a 404 when the vereniging does not exist.
    pub async fn read_only(self) -> laravel::Result<Option<ReadOnly>> {
        let vereniging = Vereniging::find_or_fail(self).await?;
        let today = today()?;
        Ok(if vereniging.read_only_from().is_some_and(|from| from <= today) {
            Some(ReadOnly::Left)
        } else if vereniging.status == VerenigingStatus::Suspended {
            Some(ReadOnly::Suspended)
        } else {
            None
        })
    }

    /// Locks the vereniging's row until the transaction ends, so the work that counts or numbers
    /// the rows under it runs one at a time.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and a 404 when the vereniging does not exist.
    pub async fn lock(self) -> laravel::Result<()> {
        Vereniging::query()
            .filter(Vereniging::id.eq(self))
            .lock_for_update()
            .first_or_fail()
            .await
            .map(drop)
    }

    /// Runs a request or a job inside this vereniging, in one transaction.
    ///
    /// Every query on the default connection joins the transaction, and row-level security shows
    /// it this vereniging only. The setting ends with the transaction, so a pooled connection
    /// never carries it to its next user.
    ///
    /// # Errors
    ///
    /// Returns the error of `work` after rolling back, or the database's error.
    pub async fn scope<T>(self, work: impl AsyncFnOnce() -> laravel::Result<T>) -> laravel::Result<T> {
        db::transaction(async |_| {
            let outer = db::query!("SELECT current_setting('opencash.vereniging_id', true)")
                .scalar::<Option<String>>()
                .await?
                .flatten()
                .unwrap_or_default();
            set_current(&self.to_string()).await?;
            let result = work().await?;
            // A nested scope shares the outer transaction, which must get its own vereniging back.
            set_current(&outer).await?;

            Ok(result)
        })
        .await
    }
}

async fn set_current(id: &str) -> laravel::Result<()> {
    db::query!("SELECT set_config('opencash.vereniging_id', {id}, true)")
        .statement()
        .await
        .map(drop)
}

/// Who may connect an integration of the vereniging: its sign-in issuer and domains, or Mollie.
pub struct IntegrationPolicy;

#[policy]
impl IntegrationPolicy {
    /// Allows the penningmeester of an active vereniging; a pending one reaches no third party until
    /// the OpenCash team approved it (ARCHITECTURE 4.3).
    pub async fn connect(user: &User) -> laravel::Result<bool> {
        let penningmeester = user
            .role()
            .await?
            .is_some_and(|role| role.kind == RoleKind::Penningmeester);
        if !penningmeester {
            return Ok(false);
        }
        let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;

        Ok(vereniging.status == VerenigingStatus::Active)
    }
}

#[cfg(test)]
mod tests;
