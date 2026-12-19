// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The recovery of an account that lost every passkey: an own recovery code and a code e-mailed to
//! the account's address, then a new passkey.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use laravel::db;
use laravel::mail::Mailable;
use laravel::time::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use webauthn_rs::prelude::{PasskeyRegistration, RegisterPublicKeyCredential, Webauthn};

use super::notice::PasskeyChange;
use super::{Passkey, PasskeyError, lock};
use crate::http::handlers::language::Locale;
use crate::models::{AuditAction, AuditRecord, MailKind, User, UserId, Vereniging, VerenigingId};

/// How long the e-mailed code works, and the new passkey may be made after it.
// NOTE: ASVS 5.0 6.5.5: an out-of-band code lives 10 minutes at most.
const LIFETIME: SignedDuration = SignedDuration::from_mins(10);

/// How many wrong e-mailed codes a recovery takes before it ends.
// NOTE: ASVS 5.0 6.6.3: a code of 6 digits needs a limit on guesses; 5 in 10^6 leaves 1 in 200 000.
const ATTEMPTS: u8 = 5;

/// A recovery that waits for the e-mailed code, kept in the session that asked for it (ASVS 5.0
/// 6.6.2).
#[derive(Serialize, Deserialize)]
pub struct Recovery {
    pub vereniging: VerenigingId,
    /// The account and the hash of its recovery code, when the address and the code matched.
    account: Option<(UserId, Vec<u8>)>,
    /// The SHA-256 of the e-mailed code.
    emailed: Vec<u8>,
    issued: Timestamp,
    attempts: u8,
}

/// What the e-mailed code a user typed did to a recovery.
pub enum Check {
    /// The code matched: the account may make a new passkey.
    Passed(Recovered),
    /// The code was wrong, and the recovery takes another attempt.
    Wrong(Recovery),
    /// The recovery is over: it expired, ran out of attempts, or never matched an account.
    Over,
}

/// An account whose recovery passed both codes, in the session until its new passkey is made.
#[derive(Serialize, Deserialize)]
pub struct Recovered {
    pub vereniging: VerenigingId,
    pub user: UserId,
    code: Vec<u8>,
    issued: Timestamp,
    /// The challenge of the new passkey, once its page made one.
    pub registration: Option<PasskeyRegistration>,
}

impl Recovery {
    /// Starts a recovery in a vereniging from an e-mail address and a recovery code, and e-mails a
    /// new code when both name the same account.
    ///
    /// Every answer looks the same: whether the address and the code matched shows only in the
    /// mailbox (ASVS 5.0 6.3.8).
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](crate::encryption::KeyError) when the data key cannot be unwrapped,
    /// and the database's error.
    pub async fn start(vereniging: &Vereniging, email: &str, code: &str, locale: Locale) -> laravel::Result<Self> {
        let index = User::index_of_email(vereniging.id, email).await?;
        let hash = hash(&normalised(code));
        let emailed = six_digits()?;
        let (account, recipient) = vereniging
            .id
            .scope(async || {
                // One query whether or not the address exists, so the answer takes the same time.
                let user = db::query!(
                    "SELECT users.id FROM recovery_codes JOIN users ON users.id = recovery_codes.user_id
                     WHERE users.email_index = {index} AND recovery_codes.hash = {hash}
                       AND recovery_codes.used_at IS NULL"
                )
                .scalar::<UserId>()
                .await?;
                let Some(user) = user else {
                    return Ok((None, None));
                };
                let user = User::find_or_fail(user).await?;

                Ok((
                    Some((user.id, hash.clone())),
                    Some((user.language().await?, user.person().await?)),
                ))
            })
            .await?;
        let mail = RecoveryCodeMail::new(recipient.as_ref().map_or(locale, |(locale, _)| *locale), &emailed)?;
        if let Some((_, person)) = &recipient
            && let Some(pending) = MailKind::RecoveryCode.to(person).await?
        {
            // NOTE: laravel-rust 0.4 mail.md, "Queueing mail": a queued mail is encrypted with the
            // application key, so the code is no plaintext in the queue.
            pending.queue(mail).await?;
        }

        Ok(Self {
            vereniging: vereniging.id,
            account,
            emailed: hash_bytes(emailed.as_bytes()),
            issued: laravel::now().timestamp(),
            attempts: 0,
        })
    }

    /// Tells whether the address and the recovery code named the same account.
    pub fn matched(&self) -> bool {
        self.account.is_some()
    }

    /// Checks the e-mailed code a user typed. A recovery that never matched an account refuses
    /// every code, as a wrong one.
    pub fn check(mut self, typed: &str) -> Check {
        if laravel::now().timestamp().duration_since(self.issued) >= LIFETIME {
            return Check::Over;
        }
        let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
        match self.account.take() {
            Some((user, code)) if hash_bytes(digits.as_bytes()) == self.emailed => Check::Passed(Recovered {
                vereniging: self.vereniging,
                user,
                code,
                issued: laravel::now().timestamp(),
                registration: None,
            }),
            account => {
                self.account = account;
                self.attempts += 1;
                if self.attempts < ATTEMPTS {
                    Check::Wrong(self)
                } else {
                    Check::Over
                }
            }
        }
    }
}

impl Recovered {
    /// Tells whether the new passkey may still be made.
    pub fn holds(&self) -> bool {
        laravel::now().timestamp().duration_since(self.issued) < LIFETIME
    }
}

impl Passkey {
    /// Stores the new passkey of a recovered account and uses its recovery code, then records the
    /// recovery and queues its notices. Runs in the account's vereniging.
    ///
    /// # Errors
    ///
    /// Returns [`PasskeyError::Refused`] when the answer does not verify, the credential is stored
    /// already or the recovery code was used meanwhile, and the database's error.
    // NOTE: NIST SP 800-63B-4 §4.2.2.2 and ASVS 5.0 6.4.4: a recovery takes two methods, here an own
    // recovery code and a code e-mailed to the address of record (docs/ARCHITECTURE.md 4.4).
    pub async fn recover(
        webauthn: &Webauthn,
        recovered: &Recovered,
        answer: &RegisterPublicKeyCredential,
        state: &PasskeyRegistration,
        name: &str,
    ) -> laravel::Result<User> {
        let credential = webauthn
            .finish_passkey_registration(answer, state)
            .map_err(|_| PasskeyError::Refused)?;
        let user = User::find_or_fail(recovered.user).await?;
        lock(&user).await?;
        let used = db::query!(
            "UPDATE recovery_codes SET used_at = now()
             WHERE user_id = {user.id} AND hash = {recovered.code} AND used_at IS NULL"
        )
        .update()
        .await?;
        if used != 1 {
            return Err(PasskeyError::Refused.into());
        }
        Self::store(&user, &credential, name).await.map_err(|error| {
            if db::is_unique_violation(&error) {
                PasskeyError::Refused.into()
            } else {
                error
            }
        })?;
        AuditRecord::write(Some(user.id), AuditAction::RecoveryCodeUsed, user.id.into(), None).await?;
        Self::notify(&user, PasskeyChange::Recovered).await?;

        Ok(user)
    }
}

/// The e-mail with the code that, with a recovery code, lets a user make a new passkey.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.recovery-code")]
pub struct RecoveryCodeMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    code: String,
    minutes: i64,
}

impl RecoveryCodeMail {
    /// Writes the e-mail of `code` in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, code: &str) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "recovery_code")?;
        let why = crate::mail::why(&t, "recovery_code")?;

        Ok(Self {
            subject,
            t,
            why,
            locale,
            code: code.to_owned(),
            minutes: LIFETIME.as_mins(),
        })
    }
}

impl RecoveryCodeMail {
    /// Returns the code the e-mail carries.
    pub fn code(&self) -> &str {
        &self.code
    }
}

/// Returns a recovery code as the enrolment wrote it: lower-case hexadecimal, without the spaces
/// or dashes a person may type between its groups.
fn normalised(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|char| char.to_ascii_lowercase())
        .collect()
}

fn hash(code: &str) -> Vec<u8> {
    hash_bytes(code.as_bytes())
}

fn hash_bytes(bytes: &[u8]) -> Vec<u8> {
    digest(&SHA256, bytes).as_ref().to_vec()
}

/// Draws a code of 6 random digits, every one equally likely.
// NOTE: ASVS 5.0 6.5.3 and 6.5.4: from a CSPRNG, with about 20 bits of entropy. Values at or above
// the largest multiple of 10^6 below 2^32 are drawn again, so no code is likelier.
/// Returns a code of six digits from the system's random source, without modulo bias.
pub(crate) fn six_digits() -> laravel::Result<String> {
    const BOUND: u32 = u32::MAX - u32::MAX % 1_000_000;
    let random = SystemRandom::new();
    loop {
        let mut bytes = [0_u8; 4];
        random.fill(&mut bytes).map_err(|_| PasskeyError::Refused)?;
        let value = u32::from_be_bytes(bytes);
        if value < BOUND {
            return Ok(format!("{:06}", value % 1_000_000));
        }
    }
}
