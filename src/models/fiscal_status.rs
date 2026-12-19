// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Authorizable;
use laravel::model::{model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::{Field, RuleError, ValidationRule, invalid};
use serde::{Deserialize, Serialize};

use crate::encryption;
use crate::models::btw_aangifte::is_aangegeven;
use crate::models::{Account, AuditAction, AuditRecord, BoekjaarPolicy, ShowWhen, User, Vereniging, VerenigingId};

super::id! {
    /// Identifies a row of the btw status.
    BtwStatusId
}

/// Whether a vereniging files btw aangifte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BtwPlicht {
    BtwPlichtig,
    /// Registered under the kleineondernemersregeling, which files no aangifte (Wet OB 1968
    /// art. 25a).
    Kor,
    NietBtwPlichtig,
}

/// The btw status of a vereniging from `ingangsdatum` on, until the next row. A vereniging without
/// a row is niet btw-plichtig.
#[model(table = "btw_status")]
pub struct BtwStatus {
    pub id: BtwStatusId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub ingangsdatum: Date,
    pub status: BtwPlicht,
}

impl BtwStatus {
    /// Sets the btw status from `ingangsdatum` on; a row on the same date is replaced.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `ingangsdatum`
    /// inside a tijdvak marked as aangegeven, which the database refuses, and the database's error.
    pub async fn set(actor: &User, ingangsdatum: Date, status: BtwPlicht) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let set = Self::upsert(
            row!([Self { ingangsdatum, status }]),
            (Self::vereniging_id, Self::ingangsdatum),
            (Self::status,),
        )
        .await;
        match set {
            Err(error) if is_aangegeven(&error) => invalid!(ingangsdatum => "btwTijdvakAangegeven"),
            set => set?,
        };

        AuditRecord::write(
            Some(actor.id),
            AuditAction::BtwStatusChanged,
            actor.vereniging_id.into(),
            None,
        )
        .await
    }
    /// Tells whether `vereniging` is btw-plichtig on `day`: its last status from before or on that
    /// day says so. Without a status it is not.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn plichtig_on(vereniging: VerenigingId, day: Date) -> laravel::Result<bool> {
        let status = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::ingangsdatum.le(day))
            .order_by(Self::ingangsdatum.desc())
            .first()
            .await?;

        Ok(status.is_some_and(|status| status.status == BtwPlicht::BtwPlichtig))
    }

    /// Returns the first day `vereniging` was btw-plichtig, or none when it never was.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn plichtig_since(vereniging: VerenigingId) -> laravel::Result<Option<Date>> {
        Ok(Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::status.eq(BtwPlicht::BtwPlichtig))
            .order_by(Self::ingangsdatum)
            .first()
            .await?
            .map(|status| status.ingangsdatum))
    }

    /// Tells whether `vereniging` is or was an ondernemer for the btw: btw-plichtig or in the
    /// kleineondernemersregeling, which only an ondernemer chooses (Wet OB 1968 art. 25a lid 1).
    /// The Belastingdienst gives every ondernemer it registers a btw-id (Belastingdienst, "Btw-id").
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn ever_ondernemer(vereniging: VerenigingId) -> laravel::Result<bool> {
        Ok(Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::status.ne(BtwPlicht::NietBtwPlichtig))
            .first()
            .await?
            .is_some())
    }
}

/// The switches that show the vpb, voorraad and boekverkoop accounts.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct FiscalSwitches {
    pub vpb_plichtig: bool,
    pub voorraad: bool,
    pub boekverkoop: bool,
}

impl Vereniging {
    /// Sets or removes the btw-id of the actor's vereniging, which the input checked as `NL`, 9
    /// digits, `B` and 2 digits.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a [`KeyError`](encryption::KeyError) when the data key
    /// cannot be unwrapped, and the database's error.
    ///
    /// [`KeyError`](encryption::KeyError): crate::encryption::KeyError
    pub async fn set_btw_id(actor: &User, btw_id: Option<&str>) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let id = actor.vereniging_id;
        let btw_id = match btw_id {
            Some(value) => Some(
                encryption::encrypt(id, &encryption::record("verenigingen", id, "btw_id"), value.as_bytes()).await?,
            ),
            None => None,
        };
        let vereniging = Self::query().filter(Self::id.eq(id));
        update!(vereniging { btw_id }).await?;

        AuditRecord::write(Some(actor.id), AuditAction::BtwIdChanged, id.into(), None).await
    }

    /// Decrypts the btw-id, if the penningmeester entered one.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the btw-id does not decrypt for this vereniging.
    ///
    /// [`KeyError`](encryption::KeyError): crate::encryption::KeyError
    pub async fn decrypt_btw_id(&self) -> laravel::Result<Option<String>> {
        let Some(ciphertext) = &self.btw_id else {
            return Ok(None);
        };
        encryption::decrypt_text(
            self.id,
            &encryption::record("verenigingen", self.id, "btw_id"),
            ciphertext,
        )
        .await
        .map(Some)
    }

    /// Sets or removes the omzetbelastingnummer of the actor's vereniging, which the input checked
    /// with [`Omzetbelastingnummer`].
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a [`KeyError`](encryption::KeyError) when the data key
    /// cannot be unwrapped, and the database's error.
    ///
    /// [`KeyError`](encryption::KeyError): crate::encryption::KeyError
    pub async fn set_omzetbelastingnummer(actor: &User, number: Option<&str>) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let id = actor.vereniging_id;
        let omzetbelastingnummer = match number {
            Some(value) => Some(
                encryption::encrypt(
                    id,
                    &encryption::record("verenigingen", id, "omzetbelastingnummer"),
                    value.as_bytes(),
                )
                .await?,
            ),
            None => None,
        };
        let vereniging = Self::query().filter(Self::id.eq(id));
        update!(vereniging { omzetbelastingnummer }).await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::OmzetbelastingnummerChanged,
            id.into(),
            None,
        )
        .await
    }

    /// Decrypts the omzetbelastingnummer, if the penningmeester entered one.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt for this vereniging.
    ///
    /// [`KeyError`](encryption::KeyError): crate::encryption::KeyError
    pub async fn decrypt_omzetbelastingnummer(&self) -> laravel::Result<Option<String>> {
        let Some(ciphertext) = &self.omzetbelastingnummer else {
            return Ok(None);
        };
        encryption::decrypt_text(
            self.id,
            &encryption::record("verenigingen", self.id, "omzetbelastingnummer"),
            ciphertext,
        )
        .await
        .map(Some)
    }

    /// Sets the switches of the actor's vereniging. Turning boekverkoop on enables its accounts.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    pub async fn set_switches(actor: &User, switches: FiscalSwitches) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let FiscalSwitches {
            vpb_plichtig,
            voorraad,
            boekverkoop,
        } = switches;
        let vereniging = Self::query().filter(Self::id.eq(actor.vereniging_id));
        update!(vereniging {
            vpb_plichtig,
            voorraad,
            boekverkoop
        })
        .await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::FiscalSwitchesChanged,
            actor.vereniging_id.into(),
            None,
        )
        .await?;
        if !boekverkoop {
            return Ok(());
        }

        let off = Account::query()
            .filter(Account::vereniging_id.eq(actor.vereniging_id))
            .filter(Account::show_when.eq(ShowWhen::Boekverkoop))
            .filter(Account::enabled.eq(false))
            .get()
            .await?;
        for mut account in off {
            update!(account { enabled: true }).await?;
            AuditRecord::write(Some(actor.id), AuditAction::AccountChanged, account.id.into(), None).await?;
        }

        Ok(())
    }
}

/// The rule an omzetbelastingnummer meets: a fiscal number of 9 digits that passes the elfproef and
/// does not start with `000`, the letter `B`, and a subnummer of 2 digits other than `00`. The
/// rejection names the rule that failed.
// NOTE: Belastingdienst ODB, Omzetbelasting Aangifte 2027 NT21, element 621088 "omzetbelastingnummer
// ondernemer", rules 2082151 to 2082155 and 1029324 (elfproef: weights 9 down to 2, #81).
pub struct Omzetbelastingnummer;

/// Why a text is no omzetbelastingnummer.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotAnOmzetbelastingnummer {
    /// Not 9 digits, a capital `B` and 2 digits (rules 2082151, 2082152 and 2082154).
    #[error("an omzetbelastingnummer is 9 digits, B and 2 digits")]
    Format,
    /// The fiscal number starts with `000` (rule 2082153).
    #[error("the fiscal number starts with 000")]
    Zeros,
    /// The subnummer is `00` (rule 2082155).
    #[error("the subnummer is 00")]
    Subnummer,
    /// The fiscal number fails the elfproef (rule 1029324).
    #[error("the fiscal number fails the elfproef")]
    Elfproef,
}

impl NotAnOmzetbelastingnummer {
    /// The key of the message the page shows.
    fn key(&self) -> &'static str {
        match self {
            Self::Format => "omzetbelastingnummer",
            Self::Zeros => "omzetbelastingnummerZeros",
            Self::Subnummer => "omzetbelastingnummerSubnummer",
            Self::Elfproef => "omzetbelastingnummerElfproef",
        }
    }
}

impl Omzetbelastingnummer {
    /// Checks `text` against the rules of the omzetbelastingnummer.
    ///
    /// # Errors
    ///
    /// Returns the first rule `text` fails.
    pub fn check(text: &str) -> Result<(), NotAnOmzetbelastingnummer> {
        let bytes = text.as_bytes();
        let [fiscal @ .., b'B', s1, s2] = bytes else {
            return Err(NotAnOmzetbelastingnummer::Format);
        };
        let digits: Vec<u32> = fiscal
            .iter()
            .filter_map(|byte| char::from(*byte).to_digit(10))
            .collect();
        if fiscal.len() != 9 || digits.len() != 9 || !s1.is_ascii_digit() || !s2.is_ascii_digit() {
            return Err(NotAnOmzetbelastingnummer::Format);
        }
        if fiscal.starts_with(b"000") {
            return Err(NotAnOmzetbelastingnummer::Zeros);
        }
        if [*s1, *s2] == *b"00" {
            return Err(NotAnOmzetbelastingnummer::Subnummer);
        }
        let sum: u32 = digits
            .iter()
            .take(8)
            .zip((2..=9).rev())
            .map(|(digit, weight)| digit * weight)
            .sum();
        if digits.get(8) != Some(&(sum % 11)) {
            return Err(NotAnOmzetbelastingnummer::Elfproef);
        }

        Ok(())
    }
}

impl ValidationRule for Omzetbelastingnummer {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let checked = field
            .value
            .and_then(|value| value.as_str())
            .map_or(Err(NotAnOmzetbelastingnummer::Format), Self::check);
        checked.map_err(|reason| field.reject(reason.key()))
    }
}
