// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The signup of a new vereniging: the code that confirms the applicant's address, and the founding
//! of a pending administration with the metadata the review of the OpenCash team reads
//! (`docs/ARCHITECTURE.md` 4.3).

use aws_lc_rs::digest::{SHA256, digest};
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{SignedDuration, Timestamp};
use opencash_money::Cents;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use webauthn_rs::prelude::Passkey as Credential;

use super::agreement::{self, AgreementAcceptance};
use super::passkey::six_digits;
use super::{
    BtwPlicht, BtwStatus, Invitation, Length, Passkey, Person, User, UserId, Vereniging, VerenigingId, VerenigingStatus,
};
use crate::encryption;
use crate::kvk::{KvkCheck, KvkNumber};
use crate::mail::SignupCodeMail;
use crate::models::Locale;

/// How the applicant signed in when the vereniging was founded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SignupSignIn {
    Passkey,
    /// Through the vereniging's own Congressus issuer.
    Congressus,
}

/// The applicant's place in the bestuur, which the review compares with the handelsregister.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BoardRole {
    Voorzitter,
    Secretaris,
    Penningmeester,
    Bestuurslid,
}

/// The kind of vereniging the applicant names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VerenigingKind {
    Studievereniging,
    Studentenvereniging,
    Sportvereniging,
    Overig,
}

/// The metadata of a signup the review reads, beside the vereniging it founded.
#[model(table = "signups")]
pub struct Signup {
    #[key]
    #[default]
    pub vereniging_id: VerenigingId,
    #[default]
    pub submitted_at: Timestamp,
    pub kvk_number: Option<String>,
    pub kvk_check: KvkCheck,
    pub city: String,
    pub sign_in: SignupSignIn,
    pub email_domain: String,
    pub board_role: BoardRole,
    pub about: Option<String>,
    pub link: Option<String>,
    pub kind: Option<VerenigingKind>,
    pub btw_plichtig: Option<bool>,
    /// Name and plaats as [`match_key`] gives them.
    pub name_key: String,
    /// The platform blind index of the bestuur's general address.
    pub role_address_index: Vec<u8>,
    /// The earliest administration or application this signup may double, for the review.
    #[default]
    pub duplicate_of: Option<VerenigingId>,
    #[default]
    pub duplicate_on: Option<DuplicateOn>,
}

/// Who applied and how the vereniging is reached, for the review and to contact the applicant
/// (owner, 2026-12-21, #1394). It is sealed under OpenBao's platform key `signup-contacts`, never
/// under the vereniging's key, so the admin dashboard opens it; the vereniging's id inside binds it
/// to its row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignupContact {
    pub vereniging: VerenigingId,
    pub name: String,
    pub email: String,
    /// The vereniging's general e-mail address, such as `bestuur@`.
    pub role_address: String,
}

impl SignupContact {
    /// Seals the contact and stores it beside the signup of the current vereniging.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::encryption::KeyError`] or the database's error.
    pub async fn store(&self, applicant: UserId) -> laravel::Result<()> {
        let contact = encryption::seal_signup_contact(&serde_json::to_vec(self)?).await?;
        let vereniging = self.vereniging;
        // The app holds no SELECT on the table, so the insert returns nothing.
        db::query!(
            "INSERT INTO signup_contacts (vereniging_id, user_id, contact) VALUES ({vereniging}, {applicant}, {contact})"
        )
        .insert()
        .await?;

        Ok(())
    }

    /// Opens the contact the admin view gives for `vereniging`.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::encryption::KeyError`] when OpenBao fails, or
    /// [`crate::encryption::KeyError::Undecryptable`] for a contact of another vereniging.
    pub async fn open(vereniging: VerenigingId, sealed: &str) -> laravel::Result<Self> {
        let contact: Self = serde_json::from_slice(&encryption::open_signup_contact(sealed).await?)?;
        if contact.vereniging != vereniging {
            return Err(encryption::KeyError::Undecryptable.into());
        }

        Ok(contact)
    }

    /// Erases every contact whose signup was last approved or rejected 30 days ago or longer,
    /// counted in Dutch calendar days, and returns how many went.
    ///
    /// # Errors
    ///
    /// Fails when the database refuses the erase.
    // NOTE: AVG art. 5 lid 1 onder c and e; owner decision of 2026-12-21 (#1439): after the decision
    // the review needs no contact.
    pub async fn erase_decided() -> laravel::Result<i64> {
        let first_kept = super::today()?
            .checked_sub(29.days())?
            .in_tz("Europe/Amsterdam")?
            .timestamp();
        Ok(db::query!("SELECT erase_signup_contacts({first_kept})")
            .scalar::<i64>()
            .await?
            .unwrap_or_default())
    }
}

/// What a signup shares with the administration it may double.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateOn {
    /// The same name and plaats.
    Name,
    /// The same general address of the bestuur.
    Address,
}

/// Returns name and plaats in lower case, without diacritics and with single spaces, so two
/// spellings of one vereniging compare equal.
// NOTE: owner, 2026-12-20 (#1264): exact after this, nothing dropped from the name itself.
#[must_use]
pub fn match_key(name: &str, city: &str) -> String {
    let plain = |text: &str| {
        let folded: String = text
            .nfd()
            .filter(|c| !is_combining_mark(*c))
            .flat_map(char::to_lowercase)
            .collect();
        folded.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    format!("{}\n{}", plain(name), plain(city))
}

/// The vereniging a signup names: with a KvK number and what the KvK source said of it, or with a
/// description and a public link.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignupVereniging {
    pub name: String,
    pub kvk_number: Option<KvkNumber>,
    pub kvk_check: KvkCheck,
    pub about: Option<String>,
    pub link: Option<String>,
    pub city: String,
    pub kind: VerenigingKind,
    pub btw_plichtig: bool,
    pub boekjaar_start: Date,
    /// The address of the bestuur, such as `bestuur@`, for the notices of `docs/ARCHITECTURE.md` 4.11.
    pub role_address: String,
    /// The activeringsgrens in cents, when the applicant knows it.
    #[serde(default)]
    pub activeringsgrens: Option<Cents>,
}

/// Everything a signup gathered before its passkey founds the vereniging.
pub struct Application<'a> {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub applicant: &'a Person,
    pub board_role: BoardRole,
    pub registration: &'a SignupVereniging,
    pub sign_in: SignupSignIn,
}

impl Signup {
    /// Founds the pending vereniging of an application with the applicant as its first
    /// penningmeester, stores the passkey `credential` and accepts the invitation, in the current
    /// vereniging, which must be the application's. Returns the user and the recovery codes.
    ///
    /// # Errors
    ///
    /// Returns the database's error, a unique violation for a KvK number another administration
    /// holds, a key error, and the errors of [`Passkey::enrol`].
    pub async fn found(
        application: Application<'_>,
        credential: &Credential,
        passkey_name: &str,
    ) -> laravel::Result<(User, Vec<String>)> {
        let Application {
            vereniging: id,
            registration,
            applicant,
            ..
        } = application;
        let kvk_number = registration.kvk_number.as_ref().map(KvkNumber::as_str);
        create!(Vereniging {
            id,
            name: &registration.name,
            status: VerenigingStatus::Pending,
            kvk_number,
        })
        .await?;
        encryption::store_data_key(id).await?;
        let mut vereniging = Vereniging::find_or_fail(id).await?;
        let role_address = Some(
            encryption::encrypt(
                id,
                &encryption::record("verenigingen", id, "role_address"),
                registration.role_address.as_bytes(),
            )
            .await?,
        );
        update!(vereniging { role_address }).await?;
        if let Some(grens) = registration.activeringsgrens {
            db::query!("UPDATE verenigingen SET activeringsgrens = {grens} WHERE id = {id}")
                .update()
                .await?;
        }
        let user = User::register_as(application.user, id, &applicant.name, &applicant.email).await?;
        Vereniging::furnish(&user, registration.boekjaar_start, Length::TwelveMonths, "signup").await?;
        let name_key = match_key(&registration.name, &registration.city);
        let role_address_index = encryption::sign_in_index(&registration.role_address).await?;
        let with_kvk = kvk_number.is_some();
        let double =
            db::query!("SELECT vereniging, reason FROM signup_double({name_key}, {role_address_index}, {with_kvk})")
                .select_one()
                .await?
                .or_abort(500)?;
        let duplicate_of: Option<VerenigingId> = double.try_get("vereniging")?;
        let duplicate_on = match double.try_get::<Option<String>>("reason")?.as_deref() {
            Some("name") => Some(DuplicateOn::Name),
            Some(_) => Some(DuplicateOn::Address),
            None => None,
        };
        let email_domain = applicant
            .email
            .rsplit_once('@')
            .map_or_else(String::new, |(_, domain)| domain.to_lowercase());
        create!(Self {
            vereniging_id: id,
            kvk_number,
            kvk_check: registration.kvk_check,
            city: &registration.city,
            sign_in: application.sign_in,
            email_domain,
            board_role: application.board_role,
            about: registration.about.as_deref(),
            link: registration.link.as_deref(),
            kind: registration.kind,
            btw_plichtig: registration.btw_plichtig,
            name_key: &name_key,
            role_address_index: &role_address_index,
            duplicate_of,
            duplicate_on,
        })
        .await?;
        SignupContact {
            vereniging: id,
            name: applicant.name.clone(),
            email: applicant.email.clone(),
            role_address: registration.role_address.clone(),
        }
        .store(user.id)
        .await?;
        let codes = Passkey::enrol(&user, credential, passkey_name).await?;
        let invitation = Invitation::query()
            .filter(Invitation::user_id.eq(user.id))
            .first_or_fail()
            .await?;
        invitation.accept().await?;
        // NOTE: #573 (owner, 2026-12-18): the signup's answer sets the default btw status from the
        // first boekjaar on, which the penningmeester changes under Instellingen; without a row a
        // vereniging is niet btw-plichtig.
        if registration.btw_plichtig {
            BtwStatus::set(&user, registration.boekjaar_start, BtwPlicht::BtwPlichtig).await?;
        }
        if agreement::required() {
            AgreementAcceptance::record(&user, application.board_role).await?;
        }

        Ok((user, codes))
    }

    /// Tells whether another administration holds a KvK number.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn kvk_number_in_use(number: &KvkNumber) -> laravel::Result<bool> {
        let number = number.as_str();
        db::query!("SELECT kvk_number_in_use({number})")
            .scalar::<bool>()
            .await?
            .or_abort(500)
    }

    /// Tells whether the team has the signup of new verenigingen open, which it switches on the
    /// admin dashboard.
    ///
    /// # Errors
    ///
    /// Returns the database's error, or a `500` when the settings row is missing.
    pub async fn are_open() -> laravel::Result<bool> {
        db::query!("SELECT signups_open FROM platform_settings")
            .scalar::<bool>()
            .await?
            .or_abort(500)
    }
}

impl Vereniging {
    /// Decrypts the address of the bestuur the signup gave, if the vereniging signed up.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::encryption::KeyError`] when the address does not decrypt.
    pub async fn decrypt_role_address(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.role_address else {
            return Ok(None);
        };
        Ok(Some(
            encryption::decrypt_text(
                self.id,
                &encryption::record("verenigingen", self.id, "role_address"),
                sealed,
            )
            .await?,
        ))
    }
}

/// How long a signup code works.
// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-16): 15 minutes, once, in the session that asked.
pub const CODE_LIFETIME: SignedDuration = SignedDuration::from_mins(15);

/// How many wrong codes one code takes before the applicant asks a new one.
// NOTE: ASVS 5.0 6.6.3: a code of 6 digits needs a limit on guesses; 5 in 10^6.
pub const CODE_ATTEMPTS: u8 = 5;

/// How long the applicant waits before asking another code.
pub const CODE_INTERVAL: SignedDuration = SignedDuration::from_secs(60);

/// The code that confirms the applicant's address, kept in the signup session as its SHA-256.
#[derive(Clone, Serialize, Deserialize)]
pub struct SignupCode {
    hash: Vec<u8>,
    pub issued: Timestamp,
    pub attempts: u8,
}

/// What a typed code did.
pub enum CodeCheck {
    Confirmed,
    Wrong(SignupCode),
    Expired,
    /// The code took its last wrong attempt.
    Blocked,
}

impl SignupCode {
    /// Makes a new code and returns it with its mail.
    ///
    /// # Errors
    ///
    /// Returns an error when the random source fails or the strings of `locale` cannot be read.
    pub fn issue(locale: Locale) -> laravel::Result<(Self, SignupCodeMail)> {
        let code = six_digits()?;
        let issued = laravel::now().timestamp();
        let mail = SignupCodeMail::new(locale, &code, issued)?;

        Ok((
            Self {
                hash: digest(&SHA256, code.as_bytes()).as_ref().to_vec(),
                issued,
                attempts: 0,
            },
            mail,
        ))
    }

    /// Tells whether the code expired or took its attempts.
    #[must_use]
    pub fn over(&self) -> Option<CodeCheck> {
        if self.attempts >= CODE_ATTEMPTS {
            Some(CodeCheck::Blocked)
        } else if laravel::now().timestamp().duration_since(self.issued) >= CODE_LIFETIME {
            Some(CodeCheck::Expired)
        } else {
            None
        }
    }

    /// Checks a typed code.
    #[must_use]
    pub fn check(mut self, typed: &str) -> CodeCheck {
        if let Some(over) = self.over() {
            return over;
        }
        let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
        if digest(&SHA256, digits.as_bytes()).as_ref() == self.hash.as_slice() {
            return CodeCheck::Confirmed;
        }
        self.attempts += 1;
        if self.attempts >= CODE_ATTEMPTS {
            CodeCheck::Blocked
        } else {
            CodeCheck::Wrong(self)
        }
    }

    /// Returns the seconds before another code may be asked.
    #[must_use]
    pub fn wait(&self) -> i64 {
        let waited = laravel::now().timestamp().duration_since(self.issued);
        (CODE_INTERVAL - waited).as_secs().max(0)
    }
}
