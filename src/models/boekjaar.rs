// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::{Authorizable, policy};
use laravel::db;
use laravel::mail::Mailable;
use laravel::model::{create, model, row, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::civil::Date;
use laravel::url;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::encryption::{self, KeyError};
use crate::http::handlers::boekjaren;
use crate::http::handlers::language::Locale;
use crate::models::{
    Account, AuditAction, AuditRecord, BankError, BankLine, MailKind, Role, RoleKind, User, UserId, Vereniging,
    VerenigingId,
};

super::id! {
    /// Identifies a boekjaar.
    BoekjaarId
}

super::id! {
    /// Identifies one reopening of a boekjaar.
    ReopeningId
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
    /// Returns a [`KeyError`] when the reason does not decrypt for this reopening.
    pub async fn decrypt_reason(&self) -> laravel::Result<String> {
        let reason = encryption::decrypt(self.vereniging_id, &reason_record(self.id), &self.reason).await?;

        String::from_utf8(reason).map_err(|_| KeyError::Undecryptable.into())
    }
}

/// Where a boekjaar stands. Only an afgesloten boekjaar opens again; a vastgesteld one is final.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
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

    /// Closes an open boekjaar, once no bank line of it waits in Te verwerken.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` when the boekjaar is not
    /// open, and [`BankError::LinesWaiting`] while a bank line up to its last day waits.
    // NOTE: docs/ARCHITECTURE.md 6 (owner, 2026-12-14): a boekjaar closes only when Te verwerken is
    // empty, so the balans always agrees with the bank statement.
    pub async fn close(actor: &User, id: BoekjaarId) -> laravel::Result<()> {
        actor.authorize(BoekjaarPolicy::manage, ()).await?;
        let boekjaar = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .first_or_fail()
            .await?;
        if BankLine::waiting_until(actor.vereniging_id, boekjaar.ends_on).await? > 0 {
            return Err(BankError::LinesWaiting.into());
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
    /// when the boekjaar is not afgesloten, and a [`KeyError`] when the reason cannot be encrypted.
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
            reason: encryption::encrypt(vereniging, &reason_record(reopening), reason.as_bytes()).await?,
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

    /// Tells whether the app still shows this boekjaar on `today`: until 7 years after its end.
    /// The year after that it is reachable through the export only, and then it is deleted.
    ///
    /// # Errors
    ///
    /// Returns an error when the date leaves the calendar.
    // NOTE: BW 2:10 lid 3, AWR art. 52 lid 4 and docs/ARCHITECTURE.md 4.11 (owner, 2026-12-15).
    pub fn in_app_on(&self, today: Date) -> laravel::Result<bool> {
        Ok(today <= self.ends_on.checked_add(7.years())?)
    }

    /// Returns the last day OpenCash keeps this boekjaar: 7 years after its end plus the export
    /// year, a boekjaar end of the vereniging. `erase_boekjaar` in the database holds the same rule.
    ///
    /// # Errors
    ///
    /// Returns an error when the date leaves the calendar.
    pub fn kept_until(&self) -> laravel::Result<Date> {
        Ok(self.ends_on.checked_add(8.years())?)
    }

    /// Shows the number of an entry in this boekjaar: "2026-0042".
    pub fn entry_number(&self, number: i64) -> String {
        format!("{}-{number:04}", self.starts_on.year())
    }
}

/// The boekjaren of a vereniging, the newest first, and the one a page shows.
#[derive(Debug)]
pub struct Boekjaren {
    pub all: Vec<Boekjaar>,
    shown: usize,
}

impl Boekjaren {
    /// Loads the boekjaren of `vereniging` the app shows, without those in their export year,
    /// and picks `asked`, else the one that holds today in the Netherlands, else the newest.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a boekjaar of another vereniging, one in its export year, or a
    /// vereniging without boekjaren.
    pub async fn of(vereniging: VerenigingId, asked: Option<BoekjaarId>) -> laravel::Result<Self> {
        let today = today()?;
        let mut all = Vec::new();
        for boekjaar in Self::all(vereniging).await? {
            if boekjaar.in_app_on(today)? {
                all.push(boekjaar);
            }
        }

        Self::pick(all, asked, today)
    }

    /// Loads every boekjaar of `vereniging` the export offers, those in their export year
    /// included, and picks one as [`Boekjaren::of`] does.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a boekjaar of another vereniging or a vereniging without boekjaren.
    pub async fn exportable(vereniging: VerenigingId, asked: Option<BoekjaarId>) -> laravel::Result<Self> {
        Self::pick(Self::all(vereniging).await?, asked, today()?)
    }

    async fn all(vereniging: VerenigingId) -> laravel::Result<Vec<Boekjaar>> {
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
            None => all
                .iter()
                .position(|boekjaar| boekjaar.starts_on <= today && today <= boekjaar.ends_on)
                .or((!all.is_empty()).then_some(0)),
        }
        .or_abort(404)?;

        Ok(Self { all, shown })
    }

    /// Returns the boekjaar the page shows.
    pub fn shown(&self) -> &Boekjaar {
        &self.all[self.shown]
    }

    /// Takes the boekjaar shown.
    pub fn into_shown(mut self) -> Boekjaar {
        self.all.swap_remove(self.shown)
    }

    /// The props of the boekjaar select: every boekjaar by id and label, and the one shown.
    pub fn props(&self) -> Value {
        serde_json::json!({
            "list": self.all.iter().map(|boekjaar| serde_json::json!({ "id": boekjaar.id, "label": boekjaar.label() })).collect::<Vec<_>>(),
            "shown": self.shown().id,
        })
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

/// The e-mail that tells the bestuur who reopened a boekjaar, and why, with a link to the boekjaren.
#[derive(Debug, Mailable)]
#[mail(subject = "{subject}", view = "mail.boekjaar-reopened")]
pub struct ReopenedMail {
    subject: String,
    t: Value,
    why: String,
    locale: Locale,
    starts_on: String,
    ends_on: String,
    actor: String,
    reason: String,
    link: String,
}

/// What a [`ReopenedMail`] says: in which vereniging, which boekjaar, by whom and why.
pub struct Reopened<'a> {
    pub vereniging: &'a str,
    pub starts_on: Date,
    pub ends_on: Date,
    pub actor: &'a str,
    pub reason: String,
}

impl ReopenedMail {
    /// Writes the notice of `reopened`, shown at `link`, in `locale`.
    ///
    /// # Errors
    ///
    /// Returns an error when the strings of `locale` cannot be read.
    pub fn new(locale: Locale, reopened: Reopened<'_>, link: String) -> laravel::Result<Self> {
        let (t, subject) = crate::mail::strings(locale, "boekjaar_reopened")?;
        let why = crate::mail::why(&t, "boekjaar_reopened")?.replace(":vereniging", reopened.vereniging);
        let (starts_on, ends_on) = (reopened.starts_on.to_string(), reopened.ends_on.to_string());
        Ok(Self {
            subject: subject.replace(":from", &starts_on).replace(":to", &ends_on),
            t,
            why,
            locale,
            starts_on,
            ends_on,
            actor: reopened.actor.to_owned(),
            reason: reopened.reason,
            link,
        })
    }
}

/// The job that sends [`ReopenedMail`] to the bestuur.
///
/// It waits on the queue with ids only; the reason and the recipients are read and decrypted when
/// it runs, inside the vereniging.
#[derive(Debug, Queueable)]
pub struct ReopenedNotice {
    pub vereniging: VerenigingId,
    pub reopening: ReopeningId,
}

// NOTE: the retries of the framework's own queued mail (laravel-rust 0.4, queue::delivery). A
// retry reads again and sends once more, and writes nothing.
#[job(name = "boekjaar.reopened_notice", tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl ReopenedNotice {
    async fn handle(self) -> laravel::Result<()> {
        let vereniging = self.vereniging;
        let (people, notice) = vereniging
            .scope(async || {
                let reopening = Reopening::query()
                    .filter(Reopening::vereniging_id.eq(vereniging))
                    .filter(Reopening::id.eq(self.reopening))
                    .first_or_fail()
                    .await?;
                let boekjaar = Boekjaar::query()
                    .filter(Boekjaar::vereniging_id.eq(vereniging))
                    .filter(Boekjaar::id.eq(reopening.boekjaar_id))
                    .first_or_fail()
                    .await?;
                let actor = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.eq(reopening.reopened_by))
                    .first_or_fail()
                    .await?;
                let reason = reopening.decrypt_reason().await?;
                let bestuur = Role::current()
                    .filter(Role::vereniging_id.eq(vereniging))
                    .filter(Role::kind.is_in([RoleKind::Penningmeester, RoleKind::Bestuur]))
                    .select_column(Role::user_id);
                let bestuur = User::query()
                    .filter(User::vereniging_id.eq(vereniging))
                    .filter(User::id.is_in(bestuur))
                    .get()
                    .await?;
                let mut people = Vec::with_capacity(bestuur.len());
                for user in &bestuur {
                    people.push(user.person().await?);
                }
                let notice = ReopenedMail::new(
                    Locale::default(),
                    Reopened {
                        vereniging: &Vereniging::find_or_fail(vereniging).await?.name,
                        starts_on: boekjaar.starts_on,
                        ends_on: boekjaar.ends_on,
                        actor: &actor.person().await?.name,
                        reason,
                    },
                    url::route(boekjaren::index, ())?,
                )?;

                Ok((people, notice))
            })
            .await?;

        match MailKind::BoekjaarReopened(vereniging).to(&people).await? {
            Some(mail) => mail.send(notice).await.map(drop),
            None => Ok(()),
        }
    }
}

fn reason_record(reopening: ReopeningId) -> String {
    format!("boekjaar_reopenings/{reopening}/reason")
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
