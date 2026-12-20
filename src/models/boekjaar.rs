// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authorizable, policy};
use laravel::db;
use laravel::model::{create, model, row, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::encryption;
use crate::mail::ReopenedNotice;
use crate::models::{
    Account, AuditAction, AuditRecord, BankError, BankLine, Checklist, MollieCheck, MollieConnection, RoleKind, User,
    UserId, VerenigingId,
};

super::id! {
    /// Identifies a boekjaar.
    BoekjaarId
}

super::id! {
    /// Identifies one reopening of a boekjaar.
    ReopeningId
}

super::id! {
    /// Identifies the reason a boekjaar closed despite a warning.
    ClosingReasonId
}

/// One time a closed boekjaar opened again: who did it and why, the reason encrypted.
#[model(table = "boekjaar_reopenings")]
pub struct Reopening {
    pub id: ReopeningId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub boekjaar_id: BoekjaarId,
    pub reopened_by: UserId,
    pub reason: Vec<u8>,
}

impl Reopening {
    /// Decrypts the reason.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the reason does not decrypt for this reopening.
    pub async fn decrypt_reason(&self) -> laravel::Result<String> {
        encryption::decrypt_text(
            self.vereniging_id,
            &encryption::record("boekjaar_reopenings", self.id, "reason"),
            &self.reason,
        )
        .await
    }
}

/// Where a boekjaar stands. Only an afgesloten boekjaar opens again; a vastgesteld one is final.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub enum BoekjaarState {
    Open,
    Afgesloten,
    Vastgesteld,
}

/// A boekjaar of a vereniging. Each one starts the day after the one before.
#[model(table = "boekjaren")]
pub struct Boekjaar {
    pub id: BoekjaarId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub starts_on: Date,
    pub ends_on: Date,
    /// The date of the founding or the statuten change that gives this boekjaar another length
    /// than twelve months.
    pub statuten_on: Option<Date>,
    /// The last day of the boekjaar before; none for the first.
    pub follows: Option<Date>,
    #[default]
    pub state: BoekjaarState,
    /// The date of the ALV that adopted the jaarstukken.
    pub vastgesteld_on: Option<Date>,
    /// The RGS version its accounts use; a closed boekjaar keeps each account's code in
    /// `boekjaar_accounts`.
    #[default]
    pub rgs_version: String,
    /// The day the retention schedule deleted it; its row stays with its carried saldi.
    #[default]
    pub erased_on: Option<Date>,
}

/// How long a new boekjaar lasts.
#[derive(Clone, Copy, Debug)]
pub enum Length {
    /// Twelve months, as the statuten set the boekjaar.
    TwelveMonths,
    /// A shorter or longer first or transition year, after the founding or the statuten change
    /// on `statuten_on`.
    Until { ends_on: Date, statuten_on: Date },
}

impl Boekjaar {
    /// Opens the first boekjaar of the current vereniging, when it is set up.
    ///
    /// # Errors
    ///
    /// Returns the database's error, such as a check violation when the vereniging has a
    /// boekjaar already.
    pub async fn open_first(starts_on: Date, length: Length) -> laravel::Result<Self> {
        let boekjaar = Self::open(Some(starts_on), length).await?;
        Aangifteschema::open_default(boekjaar.id).await?;

        Ok(boekjaar)
    }

    /// Opens the boekjaar after the last one, on the RGS release the penningmeester confirmed
    /// (`Account::move_to_confirmed_rgs`).
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    pub async fn open_next(actor: &User, length: Length) -> laravel::Result<Self> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        Account::move_to_confirmed_rgs(actor).await?;

        Self::open(None, length).await
    }

    // NOTE: BW 2:10a: the statuten set the boekjaar; the database refuses another length
    // than twelve months without the date of the founding or the statuten change.
    async fn open(starts_on: Option<Date>, length: Length) -> laravel::Result<Self> {
        let (ends_on, statuten_on) = match length {
            Length::TwelveMonths => (None, None),
            Length::Until { ends_on, statuten_on } => (Some(ends_on), Some(statuten_on)),
        };
        let id = db::query!(
            "INSERT INTO boekjaren (starts_on, ends_on, statuten_on, follows)
             SELECT starts_on, coalesce({ends_on}, (starts_on + interval '12 months')::date - 1), {statuten_on}, last
             FROM (SELECT coalesce({starts_on}, max(ends_on) + 1) AS starts_on, max(ends_on) AS last
                   FROM boekjaren) previous
             RETURNING id"
        )
        .scalar::<BoekjaarId>()
        .await?
        .or_abort(500)?;

        Self::find_or_fail(id).await
    }

    /// Closes an open boekjaar, once no bank line of it waits in Te verwerken. While the
    /// Mollie-saldo account does not agree with Mollie at its end, Mollie cannot be asked, or a
    /// year-end point is not ticked, it closes only with `reason`, which is kept with an audit
    /// record.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when the boekjaar is not
    /// open, [`BankError::LinesWaiting`] while a bank line up to its last day waits, a validation
    /// error on `reason` for a Mollie difference, an outage or an unticked point without one, a
    /// [`KeyError`] and the database's error.
    // NOTE: docs/ARCHITECTURE.md 6 and 4.12 (owner, 2026-12-14, 2026-12-15): Te verwerken must be
    // empty; a Mollie difference or an unticked year-end point warns and goes on with a reason.
    pub async fn close(actor: &User, id: BoekjaarId, reason: Option<&str>) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let boekjaar = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .first_or_fail()
            .await?;
        if BankLine::waiting_until(actor.vereniging_id, boekjaar.ends_on).await? > 0 {
            return Err(BankError::LinesWaiting.into());
        }
        let check = MollieConnection::check(actor.vereniging_id, boekjaar.ends_on).await?;
        let open = Checklist::of(&boekjaar).await?.open();
        if check != MollieCheck::Agrees || open > 0 {
            let Some(reason) = reason.map(str::trim).filter(|reason| !reason.is_empty()) else {
                invalid!(reason => match check {
                    MollieCheck::Differs(difference) => format!("mollieDifference|{difference}"),
                    MollieCheck::Unreachable => "mollieUnreachable".to_owned(),
                    MollieCheck::Agrees => format!("yearEndOpen|{open}"),
                });
            };
            ClosingReason::keep(actor, id, check, open, reason).await?;
        }
        Self::change(actor, id, BoekjaarState::Open, BoekjaarState::Afgesloten, None).await
    }

    /// Records that the ALV adopted the jaarstukken of a closed boekjaar, which makes it final.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when the boekjaar is not
    /// afgesloten, and a check violation when the ALV was not after the boekjaar ended.
    pub async fn vaststellen(actor: &User, id: BoekjaarId, alv_on: Date) -> laravel::Result<()> {
        Self::change(
            actor,
            id,
            BoekjaarState::Afgesloten,
            BoekjaarState::Vastgesteld,
            Some(alv_on),
        )
        .await
    }

    /// Opens a closed boekjaar again and queues the e-mail that tells the bestuur why.
    ///
    /// # Errors
    ///
    /// Returns a `422` without a reason, a `403` when `actor` is not the penningmeester, a `404`
    /// when the boekjaar is not afgesloten, and a [`KeyError`](encryption::KeyError) when the reason cannot be encrypted.
    pub async fn reopen(actor: &User, id: BoekjaarId, reason: &str) -> laravel::Result<()> {
        let reason = reason.trim();
        (!reason.is_empty()).then_some(()).or_abort(422)?;
        Self::change(actor, id, BoekjaarState::Afgesloten, BoekjaarState::Open, None).await?;
        let vereniging = actor.vereniging_id;
        // The id comes first, because it is bound into the ciphertext.
        let reopening = db::query!("SELECT nextval('boekjaar_reopenings_id_seq')")
            .scalar::<ReopeningId>()
            .await?
            .or_abort(500)?;
        create!(Reopening {
            id: reopening,
            vereniging_id: vereniging,
            boekjaar_id: id,
            reopened_by: actor.id,
            reason: encryption::encrypt(
                vereniging,
                &encryption::record("boekjaar_reopenings", reopening, "reason"),
                reason.as_bytes()
            )
            .await?,
        })
        .await?;

        ReopenedNotice { vereniging, reopening }.dispatch().await.map(drop)
    }

    async fn change(
        actor: &User,
        id: BoekjaarId,
        from: BoekjaarState,
        to: BoekjaarState,
        vastgesteld_on: Option<Date>,
    ) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let boekjaar = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id))
            .filter(Self::id.eq(id))
            .filter(Self::state.eq(from));
        let changed = update!(boekjaar {
            state: to,
            vastgesteld_on
        })
        .await?;
        (changed == 1).then_some(()).or_abort(404)?;
        let action = match to {
            BoekjaarState::Open => AuditAction::BoekjaarReopened,
            BoekjaarState::Afgesloten => AuditAction::BoekjaarClosed,
            BoekjaarState::Vastgesteld => AuditAction::BoekjaarVastgesteld,
        };

        AuditRecord::write(Some(actor.id), action, id.into(), None).await
    }

    /// Names the boekjaar by its calendar years: "2026" or "2026-2027".
    pub fn label(&self) -> String {
        let (from, to) = (self.starts_on.year(), self.ends_on.year());
        if from == to {
            from.to_string()
        } else {
            format!("{from}-{to}")
        }
    }

    /// Returns the last day OpenCash keeps this boekjaar: 8 years after its end, a boekjaar end of
    /// the vereniging. `erase_boekjaar` in the database holds the same rule.
    ///
    /// # Errors
    ///
    /// Returns an error when the date leaves the calendar.
    // NOTE: BW 2:10 lid 3, AWR art. 52 lid 4 (7 years) and docs/ARCHITECTURE.md 4.11: one year more.
    pub fn kept_until(&self) -> laravel::Result<Date> {
        Ok(self.ends_on.checked_add(8.years())?)
    }

    /// Shows the number of an entry in this boekjaar: "2026-0042".
    pub fn entry_number(&self, number: i64) -> String {
        format!("{}-{number:04}", self.starts_on.year())
    }
}

/// The session key, and the request's context key, of the boekjaar the user chose in the top bar.
pub const CHOSEN_BOEKJAAR: &str = "boekjaar";

/// The boekjaren of a vereniging, the newest first, and the one a page shows.
#[derive(Debug)]
pub struct Boekjaren {
    pub all: Vec<Boekjaar>,
    shown: usize,
}

impl Boekjaren {
    /// Loads the boekjaren of `vereniging` that are not deleted, and picks `asked`, else the one the
    /// user chose in the top bar, else the current one.
    ///
    /// # Errors
    ///
    /// Returns a `404` when `asked` is a boekjaar of another vereniging, and when the vereniging has
    /// no boekjaren.
    pub async fn of(vereniging: VerenigingId, asked: Option<BoekjaarId>) -> laravel::Result<Self> {
        let all = Self::all(vereniging).await?;
        // A choice the session kept may name a boekjaar deleted since; the current one shows then.
        let chosen =
            laravel::context::get_hidden::<BoekjaarId>(CHOSEN_BOEKJAAR).filter(|id| all.iter().any(|b| b.id == *id));
        Self::pick(all, asked.or(chosen), today()?)
    }

    /// Loads the boekjaren of `vereniging` and picks the current one, whatever the user chose.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a vereniging without boekjaren.
    pub async fn current(vereniging: VerenigingId) -> laravel::Result<Self> {
        Self::pick(Self::all(vereniging).await?, None, today()?)
    }

    /// Loads the boekjaren of `vereniging` that are not deleted, the newest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn all(vereniging: VerenigingId) -> laravel::Result<Vec<Boekjaar>> {
        Boekjaar::query()
            .filter(Boekjaar::vereniging_id.eq(vereniging))
            .filter(Boekjaar::erased_on.is_null())
            .order_by(Boekjaar::starts_on.desc())
            .get()
            .await
    }

    fn pick(all: Vec<Boekjaar>, asked: Option<BoekjaarId>, today: Date) -> laravel::Result<Self> {
        let shown = match asked {
            Some(id) => all.iter().position(|boekjaar| boekjaar.id == id),
            None => Self::current_of(&all, today),
        }
        .or_abort(404)?;

        Ok(Self { all, shown })
    }

    /// The place of the boekjaar that holds `today`, else of the newest.
    fn current_of(all: &[Boekjaar], today: Date) -> Option<usize> {
        all.iter()
            .position(|boekjaar| boekjaar.starts_on <= today && today <= boekjaar.ends_on)
            .or((!all.is_empty()).then_some(0))
    }

    /// Returns the boekjaar the page shows.
    pub fn shown(&self) -> &Boekjaar {
        &self.all[self.shown]
    }

    /// Takes the boekjaar shown.
    pub fn into_shown(mut self) -> Boekjaar {
        self.all.swap_remove(self.shown)
    }

    /// The props of the boekjaar menu in the top bar: every boekjaar by id and label, whether it is
    /// closed, the one shown and the current one.
    ///
    /// # Errors
    ///
    /// Returns an error when the time zone database lacks Europe/Amsterdam.
    pub fn props(&self) -> laravel::Result<Value> {
        let current = Self::current_of(&self.all, today()?)
            .and_then(|place| self.all.get(place))
            .map(|boekjaar| boekjaar.id);
        Ok(serde_json::json!({
            "list": self.all.iter().map(|boekjaar| serde_json::json!({
                "id": boekjaar.id,
                "label": boekjaar.label(),
                "closed": boekjaar.state != BoekjaarState::Open,
            })).collect::<Vec<_>>(),
            "shown": self.shown().id,
            "current": current,
        }))
    }
}

/// Returns today's date in the Netherlands, where the boekjaren and their dates lie.
///
/// # Errors
///
/// Returns an error when the time zone database lacks Europe/Amsterdam.
pub fn today() -> laravel::Result<Date> {
    Ok(laravel::now().in_tz("Europe/Amsterdam")?.date())
}

super::id! {
    /// Identifies a row of the aangifteschema.
    AangifteschemaId
}

/// How often a vereniging files the btw aangifte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Aangifteperiode {
    Maand,
    Kwartaal,
}

/// A row of the aangifteschema: from `ingangsdatum` on, the btw tijdvakken of the vereniging are
/// calendar months, or quarters of which one opens in `eerste_maand`, until the next row.
///
/// `btw_tijdvakken(from, to)` in the database lists the tijdvakken; a boekjaar never cuts one.
#[model(table = "aangifteschema")]
pub struct Aangifteschema {
    pub id: AangifteschemaId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub ingangsdatum: Date,
    pub periode: Aangifteperiode,
    pub eerste_maand: Option<i16>,
}

impl Aangifteschema {
    // NOTE: Uitvoeringsregeling AWR 1994 art. 25 lid 1 and 2: calendar quarters, or
    // boekjaarkwartalen for a boekjaar of twelve months that is not the calendar year. The first
    // tijdvak is the one that holds the first day of the boekjaar (#276).
    async fn open_default(boekjaar: BoekjaarId) -> laravel::Result<()> {
        db::query!(
            "INSERT INTO aangifteschema (ingangsdatum, periode, eerste_maand)
             SELECT CASE WHEN twelve THEN starts_on ELSE date_trunc('quarter', starts_on)::date END, 'kwartaal',
                    CASE WHEN twelve THEN extract(month FROM starts_on) ELSE 1 END
             FROM (SELECT starts_on, ends_on + 1 = starts_on + interval '12 months' AS twelve
                   FROM boekjaren WHERE vereniging_id = current_vereniging() AND id = {boekjaar}) b"
        )
        .statement()
        .await
        .map(drop)
    }

    /// Sets the tijdvak from `ingangsdatum` on, as the aangiftebrief of the Belastingdienst lists
    /// it; `eerste_maand` is the month that opens a quarter, and none for `Maand`.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a check violation when
    /// `ingangsdatum` is not the first day of a month or `eerste_maand` does not fit `periode`.
    pub async fn set(
        actor: &User,
        ingangsdatum: Date,
        periode: Aangifteperiode,
        eerste_maand: Option<i16>,
    ) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let row = row!([Self {
            ingangsdatum,
            periode,
            eerste_maand
        }]);
        Self::upsert(
            row,
            (Self::vereniging_id, Self::ingangsdatum),
            (Self::periode, Self::eerste_maand),
        )
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::AangifteschemaChanged,
            actor.vereniging_id.into(),
            None,
        )
        .await
    }
}

/// Who may open, close, reopen and adopt a boekjaar.
pub struct BoekjaarPolicy;

#[policy]
impl BoekjaarPolicy {
    /// Allows the penningmeester.
    pub async fn manage(user: &User) -> laravel::Result<bool> {
        Ok(user
            .role()
            .await?
            .is_some_and(|role| role.kind == RoleKind::Penningmeester))
    }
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
