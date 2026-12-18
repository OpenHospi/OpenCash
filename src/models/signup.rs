// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The signup of a new vereniging: the code that confirms the applicant's address, and the founding
//! of a pending administration with the metadata the review of the OpenCash team reads
//! (`docs/ARCHITECTURE.md` 4.3).

use aws_lc_rs::digest::{SHA256, digest};
use laravel::db;
use laravel::mail::{self, Mailable};
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use laravel::time::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use webauthn_rs::prelude::Passkey as Credential;

use super::passkey::six_digits;
use super::{
    BtwPlicht, BtwStatus, Invitation, Length, Passkey, Person, User, UserId, Vereniging, VerenigingId, VerenigingStatus,
};
use crate::config::admin::AdminDashboard;
use crate::encryption;
use crate::http::handlers::language::Locale;
use crate::kvk::{KvkCheck, KvkNumber};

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
    pub fast_lane: bool,
    pub kind: Option<VerenigingKind>,
    pub btw_plichtig: Option<bool>,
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

/// The words of a legal form other than a vereniging in a name.
const OTHER_LEGAL_FORMS: [&str; 10] = [
    "stichting",
    "bv",
    "b.v.",
    "b.v",
    "nv",
    "n.v.",
    "n.v",
    "coöperatie",
    "cooperatie",
    "coop.",
];

/// Tells whether a name names a legal form other than a vereniging, such as "Stichting" or "B.V.".
#[must_use]
pub fn names_another_legal_form(name: &str) -> bool {
    name.to_lowercase()
        .split(|char: char| char.is_whitespace() || char == ',' || char == '(' || char == ')')
        .any(|word| OTHER_LEGAL_FORMS.contains(&word))
}

/// Tells whether a signup goes to the front of the review queue: the KvK check passed, the number
/// is in no other administration, the name names no other legal form, and the applicant signed in
/// through the vereniging's Congressus issuer. It never activates a vereniging by itself.
// NOTE: docs/ARCHITECTURE.md 4.3 (owner, 2026-12-15): a Congressus sign-in does not prove that the
// site belongs to the KvK number, so a person still decides. The daily cap refuses the signup itself.
#[must_use]
pub fn fast_lane(check: KvkCheck, name: &str, sign_in: SignupSignIn) -> bool {
    check == KvkCheck::Passed && sign_in == SignupSignIn::Congressus && !names_another_legal_form(name)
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
            slug: free_slug(&registration.name).await?,
            status: VerenigingStatus::Pending,
            kvk_number,
        })
        .await?;
        encryption::store_data_key(id).await?;
        let mut vereniging = Vereniging::find_or_fail(id).await?;
        let role_address =
            Some(encryption::encrypt(id, &role_address_record(id), registration.role_address.as_bytes()).await?);
        update!(vereniging { role_address }).await?;
        let user = User::register_as(application.user, id, &applicant.name, &applicant.email).await?;
        Vereniging::furnish(&user, registration.boekjaar_start, Length::TwelveMonths, "signup").await?;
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
            fast_lane: fast_lane(registration.kvk_check, &registration.name, application.sign_in),
            kind: registration.kind,
            btw_plichtig: registration.btw_plichtig,
        })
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
        let plaintext = encryption::decrypt(self.id, &role_address_record(self.id), sealed).await?;

        Ok(Some(
            String::from_utf8(plaintext).map_err(|_| encryption::KeyError::Undecryptable)?,
        ))
    }
}

fn role_address_record(id: VerenigingId) -> String {
    format!("verenigingen/{id}/role_address")
}

/// Returns the sign-in link of a name, in lower case without accents or punctuation, with a number
/// behind it when another vereniging has it.
async fn free_slug(name: &str) -> laravel::Result<String> {
    let mut base = name.ascii().slug();
    base.truncate(56);
    let base = match base.trim_end_matches('-') {
        "" => "vereniging".to_owned(),
        trimmed => trimmed.to_owned(),
    };
    let mut slug = base.clone();
    let mut number = 1;
    while Vereniging::slug_taken(&slug).await? {
        number += 1;
        slug = format!("{base}-{number}");
    }

    Ok(slug)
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

/// The e-mail with the code that confirms the address of a signup.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.signup-code")]
pub struct SignupCodeMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    code: String,
    minutes: i64,
    sent: String,
}

impl SignupCodeMail {
    /// Writes the e-mail of `code`, sent at `sent`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, code: &str, sent: Timestamp) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "signup_code")?;
        let why = crate::mail::why(&t, "signup_code")?;
        let sent = sent.in_tz("Europe/Amsterdam").map_or_else(
            |_| sent.to_string(),
            |zoned| zoned.strftime("%d-%m-%Y %H:%M").to_string(),
        );

        Ok(Self {
            subject,
            t,
            why,
            locale,
            code: code.to_owned(),
            minutes: CODE_LIFETIME.as_mins(),
            sent,
        })
    }

    /// Returns the code the e-mail carries.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }
}

/// The e-mail that tells the OpenCash team a vereniging signed up, with the metadata the admin
/// dashboard shows of it: no applicant, no address and no ledger data.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.team-signup")]
pub struct TeamSignupMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    pub vereniging: String,
    city: String,
    kind: Option<String>,
    kvk_check: String,
    fast_lane: String,
    link: String,
}

impl TeamSignupMail {
    /// Writes the notice of the signup of `vereniging` from `city`, with what its `kind` and KvK
    /// `check` are, whether it took the `fast` lane, and a `link` to it in the admin dashboard.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read or lack a label of the signup.
    pub fn new(
        locale: Locale,
        vereniging: &str,
        city: &str,
        kind: Option<VerenigingKind>,
        check: KvkCheck,
        fast: bool,
        link: String,
    ) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "team_signup")?;
        let why = crate::mail::why(&t, "team_signup")?;
        let label = |group: &str, value: Value| -> laravel::Result<String> {
            let key = String::deserialize(value)?;
            Ok(String::deserialize(&t["team_signup"][group][key.as_str()])?)
        };
        let kind = kind
            .map(|kind| label("kinds", serde_json::to_value(kind)?))
            .transpose()?;
        let kvk_check = label("kvk_checks", serde_json::to_value(check)?)?;
        let fast_lane = String::deserialize(&t["team_signup"][if fast { "yes" } else { "no" }])?;

        Ok(Self {
            subject: subject.replace(":vereniging", vereniging),
            why,
            locale,
            vereniging: vereniging.to_owned(),
            city: city.to_owned(),
            kind,
            kvk_check,
            fast_lane,
            link,
            t,
        })
    }
}

/// The job that sends [`TeamSignupMail`] to the team's address. It waits on the queue with the
/// vereniging's id only and reads the rest when it runs.
#[derive(Debug, Queueable)]
pub struct TeamSignupNotice {
    pub vereniging: VerenigingId,
}

impl TeamSignupNotice {
    /// Queues the notice of a new signup, when the team's address is set.
    ///
    /// # Errors
    ///
    /// Returns the queue's error.
    pub async fn queue(vereniging: VerenigingId) -> laravel::Result<()> {
        if laravel::config().section::<AdminDashboard>().notify_address().is_none() {
            return Ok(());
        }
        Self { vereniging }.dispatch().await.map(drop)
    }
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery); a
// retry reads again and sends once more, and writes nothing.
#[job(name = "signup.team_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl TeamSignupNotice {
    async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config();
        let Some(address) = config.section::<AdminDashboard>().notify_address() else {
            return Ok(());
        };
        let id = self.vereniging;
        let (name, signup) = id
            .scope(async || {
                Ok((
                    Vereniging::find_or_fail(id).await?.name,
                    Signup::find_or_fail(id).await?,
                ))
            })
            .await?;
        let link = route!(crate::http::handlers::admin::verenigingen::show, id)?;
        mail::to(address)
            .send(TeamSignupMail::new(
                Locale::Nl,
                &name,
                &signup.city,
                signup.kind,
                signup.kvk_check,
                signup.fast_lane,
                link,
            )?)
            .await
            .map(drop)
    }
}
