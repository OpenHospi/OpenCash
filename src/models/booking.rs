// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_money::{Amount, Balance, Cents, Side, Signed};
use serde::{Deserialize, Serialize};

use crate::models::{
    Account, AccountId, AccountKind, Boekjaar, BoekjaarState, Bookable, BtwStatus, ConceptId, DocumentId, Kostenplaats,
    KostenplaatsId, NewEntry, NewLine, PostingError, RecurringBookingId, Relatie, RelatieId, Subkostenplaats,
    SubkostenplaatsId, Vereniging, VerenigingId, relatie,
};
use crate::rules::{BtwForm, BtwTarief, BtwTariefKind};

/// The four ways the booking form starts an entry (docs/ARCHITECTURE.md 4.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum BookingKind {
    /// Money paid from a kas or bank account, split over cost categories.
    Uit,
    /// Money received on a kas or bank account, split over income categories.
    In,
    /// Money moved between two own kas or bank accounts.
    Overboeking,
    /// Debit and credit lines on any accounts.
    Memoriaal,
}

// NOTE: laravel-rust 0.4 validation.md, "Custom messages and labels": each message is a key of
// the frontend's `validation` messages, translated in the user's language.
/// Which result accounts take a line of Geld uit or Geld in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Categories {
    /// Costs for Geld uit and income for Geld in, as the booking form offers them.
    OfKind,
    /// Costs and income both, so a bank line also books a credit note received or a refund paid.
    Either,
}

/// A filled-in booking form, before it becomes an entry.
#[laravel::input]
#[validate(authenticated)]
pub struct Booking {
    #[validate(required.message("required"), invalid = "required")]
    pub kind: BookingKind,
    #[validate(required.message("required"), invalid = "date")]
    pub date: Date,
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    pub description: String,
    /// The kas or bank account money leaves (Geld uit, Overboeking) or reaches (Geld in).
    pub from: Option<AccountId>,
    /// The kas or bank account an Overboeking reaches.
    pub to: Option<AccountId>,
    /// The amount of an Overboeking.
    #[validate(min_value(1).message("amount"))]
    pub cents: Option<i64>,
    #[validate(max_items(100).message("tooManyLines"))]
    #[serde(default)]
    pub lines: Vec<BookingLine>,
    /// The author's concept this booking posts; it goes when the entry is posted.
    pub concept: Option<ConceptId>,
    /// The recurring booking whose due booking this is; its next date moves on when it posts.
    pub recurring: Option<RecurringBookingId>,
    /// Why a typed btw amount differs from the tariff by more than a cent; kept with the entry.
    #[validate(max_length(500).message("descriptionLength"))]
    pub reason: Option<String>,
    /// A document still to link, which the entry gets.
    pub document: Option<DocumentId>,
    /// A receipt or invoice uploaded with the form, which the entry gets.
    #[validate(
        mimes("pdf", "jpg", "png", "webp", "heif").message("documentKind"),
        max_kilobytes(10240).message("documentSize")
    )]
    pub files: Option<UploadedFile>,
}

/// A line of the form: a category with its amount, or a memoriaal line of debit or credit.
#[laravel::input]
#[derive(Serialize)]
pub struct BookingLine {
    #[validate(required.message("required"))]
    pub account: AccountId,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    #[validate(min_value(1).message("amount"))]
    pub cents: Option<i64>,
    #[validate(min_value(0).message("amount"))]
    pub debit: Option<i64>,
    #[validate(min_value(0).message("amount"))]
    pub credit: Option<i64>,
    /// The tariff the amount includes, on a line of Geld in or Geld uit.
    pub btw: Option<BtwTariefKind>,
    /// The btw the invoice states, when it is typed over the tariff's amount.
    #[validate(min_value(0).message("btwAmount"))]
    pub btw_cents: Option<i64>,
    /// The rubriek of the aangifte a memoriaal line counts in, as the line it corrects did.
    pub rubriek: Option<String>,
    /// The RGS mutatie code of a memoriaal line on a balans account, as the line it corrects had.
    pub rgs_mutatie: Option<String>,
    /// Who owes or is owed the amount, on an account with open items per relatie.
    pub relatie: Option<RelatieId>,
}

/// A booking form as its author saves it for later: any field may still be empty.
#[laravel::input]
#[derive(Serialize)]
#[validate(authenticated)]
pub struct Draft {
    #[validate(required.message("required"), invalid = "required")]
    pub kind: BookingKind,
    pub date: Option<Date>,
    #[validate(max_length(500).message("descriptionLength"))]
    pub description: Option<String>,
    pub from: Option<AccountId>,
    pub to: Option<AccountId>,
    #[validate(min_value(1).message("amount"))]
    pub cents: Option<i64>,
    #[validate(max_items(100).message("tooManyLines"))]
    #[serde(default)]
    pub lines: Vec<DraftLine>,
    #[validate(max_length(500).message("descriptionLength"))]
    pub reason: Option<String>,
}

/// A line of a saved form.
#[laravel::input]
#[derive(Serialize)]
pub struct DraftLine {
    pub account: Option<AccountId>,
    pub kostenplaats: Option<KostenplaatsId>,
    pub subkostenplaats: Option<SubkostenplaatsId>,
    #[validate(min_value(1).message("amount"))]
    pub cents: Option<i64>,
    #[validate(min_value(0).message("amount"))]
    pub debit: Option<i64>,
    #[validate(min_value(0).message("amount"))]
    pub credit: Option<i64>,
    pub btw: Option<BtwTariefKind>,
    #[validate(min_value(0).message("btwAmount"))]
    pub btw_cents: Option<i64>,
    pub rubriek: Option<String>,
    pub rgs_mutatie: Option<String>,
    pub relatie: Option<RelatieId>,
}

impl Draft {
    /// Turns a saved form into a booking dated `date`, so it can be checked and posted.
    ///
    /// # Errors
    ///
    /// Returns a validation error on `description` when it is empty, and on the account of a line
    /// that names none.
    pub fn booking(self, date: Date) -> laravel::Result<Booking> {
        let Some(description) = self.description.filter(|text| !text.trim().is_empty()) else {
            invalid!(description => "required");
        };
        let lines = self
            .lines
            .into_iter()
            .enumerate()
            .map(|(index, line)| {
                let Some(account) = line.account else {
                    invalid!(format!("lines.{index}.account") => "required");
                };
                Ok(BookingLine {
                    account,
                    kostenplaats: line.kostenplaats,
                    subkostenplaats: line.subkostenplaats,
                    cents: line.cents,
                    debit: line.debit,
                    credit: line.credit,
                    btw: line.btw,
                    btw_cents: line.btw_cents,
                    rubriek: line.rubriek,
                    rgs_mutatie: line.rgs_mutatie,
                    relatie: line.relatie,
                })
            })
            .collect::<laravel::Result<Vec<_>>>()?;

        Ok(Booking {
            kind: self.kind,
            date,
            description,
            from: self.from,
            to: self.to,
            cents: self.cents,
            lines,
            concept: None,
            recurring: None,
            reason: self.reason,
            document: None,
            files: None,
        })
    }
}

/// The booking OpenCash proposes for a received e-invoice, and whether its VAT is shifted to the
/// vereniging, which the proposal leaves to the penningmeester.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Purchase {
    pub form: Draft,
    pub reverse_charge: bool,
}

impl Purchase {
    /// Proposes the memoriaal of a received e-invoice on its issue date: a cost line per VAT
    /// breakdown, for the penningmeester to give an account, the deductible VAT on Te vorderen btw
    /// and the total on the crediteuren under the seller's relatie. A credit note takes the other
    /// sides. Nothing is booked.
    ///
    /// # Errors
    ///
    /// Returns the database's error and a [`KeyError`](crate::encryption::KeyError).
    // NOTE: Wet OB 1968 art. 15 lid 1 onder a: the voorbelasting is the VAT the invoice states, so
    // each rate books its BT-117 as it stands; without btw-plicht nothing is deducted and the VAT
    // is part of the cost. Reverse charge (art. 12 lid 2, category AE) and an intra-community
    // acquisition (K) state no VAT, so their cost line waits for the penningmeester's rubriek.
    pub async fn of(vereniging: VerenigingId, invoice: &opencash_ubl::Invoice) -> laravel::Result<Self> {
        use opencash_ubl::{Kind, VatCategory};
        let date = invoice.issued_on;
        let accounts = Account::bookable(vereniging, date).await?;
        // The account with the lowest number under the code, as the chart lists it.
        let first = |rgs: &str| {
            accounts
                .iter()
                .find(|account| account.rgs_code.starts_with(rgs))
                .map(|account| account.id)
        };
        let voorbelasting = first("BSchBepBoo");
        let crediteuren = first(relatie::CREDITEUREN);
        let plichtig = BtwStatus::plichtig_on(vereniging, date).await?;
        let debit = invoice.kind == Kind::Invoice;
        let line = |account, cents: Cents, rubriek: Option<&str>, relatie| {
            // A negative amount, as a corrective invoice may state, books on the other side.
            let on_debit = (cents > Cents::ZERO) == debit;
            let magnitude = cents.get().checked_abs();
            DraftLine {
                account,
                kostenplaats: None,
                subkostenplaats: None,
                cents: None,
                debit: on_debit.then_some(magnitude).flatten(),
                credit: (!on_debit).then_some(magnitude).flatten(),
                btw: None,
                btw_cents: None,
                rubriek: rubriek.map(str::to_owned),
                rgs_mutatie: None,
                relatie,
            }
        };
        let mut lines = Vec::with_capacity(invoice.breakdown.len().saturating_mul(2).saturating_add(1));
        let mut reverse_charge = false;
        for row in &invoice.breakdown {
            reverse_charge |= matches!(row.category, VatCategory::ReverseCharge | VatCategory::IntraCommunity);
            let deductible = plichtig && row.category == VatCategory::Standard && voorbelasting.is_some();
            let rubriek = deductible.then_some("5b");
            let cost = if deductible {
                row.taxable
            } else {
                row.taxable.checked_add(row.tax)?
            };
            if cost != Cents::ZERO {
                lines.push(line(None, cost, rubriek, None));
            }
            if deductible && row.tax != Cents::ZERO {
                lines.push(line(voorbelasting, row.tax, rubriek, None));
            }
        }
        let relatie = Relatie::of_seller(vereniging, &invoice.seller).await?;
        lines.push(line(
            crediteuren,
            Cents::ZERO.checked_sub(invoice.gross)?,
            None,
            relatie,
        ));

        Ok(Self {
            form: Draft {
                kind: BookingKind::Memoriaal,
                date: Some(date),
                description: Some(format!("{} {}", invoice.seller.name, invoice.number)),
                from: None,
                to: None,
                cents: None,
                lines,
                reason: None,
            },
            reverse_charge,
        })
    }
}

/// The accounts, kostenplaatsen and subkostenplaatsen a line may name.
struct Choices {
    accounts: HashMap<AccountId, Bookable>,
    kostenplaatsen: HashSet<KostenplaatsId>,
    /// The active subkostenplaatsen with their kostenplaats; empty while the layer is off.
    subkostenplaatsen: HashMap<SubkostenplaatsId, KostenplaatsId>,
    /// Whether the vereniging is btw-plichtig on the booking's date.
    btw_plichtig: bool,
    relaties: HashSet<RelatieId>,
}

impl Booking {
    /// Turns the form into a balanced entry of `vereniging`. Geld uit and Geld in get the kas or
    /// bank line that balances their categories, which `categories` limits.
    ///
    /// # Errors
    ///
    /// Returns a validation error on the field that names a disabled or unknown account, an
    /// inactive kostenplaats or subkostenplaats, a date outside an open boekjaar, a memoriaal that
    /// does not balance, amounts too large to add up, a typed btw amount not below its line's
    /// amount, or one that differs from its tariff by more than a cent without a reason.
    pub async fn entry(self, vereniging: VerenigingId, categories: Categories) -> laravel::Result<NewEntry> {
        self.build(vereniging, categories, None).await
    }

    /// Turns a Geld uit or Geld in form into a balanced entry of `vereniging` whose total goes to
    /// `counter`, an account of the ledger, in place of a kas or bank account.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Booking::entry`], and a validation error on `account` when
    /// `counter` is no enabled account.
    pub async fn entry_against(
        self,
        vereniging: VerenigingId,
        categories: Categories,
        counter: AccountId,
    ) -> laravel::Result<NewEntry> {
        self.build(vereniging, categories, Some(counter)).await
    }

    async fn build(
        self,
        vereniging: VerenigingId,
        categories: Categories,
        counter: Option<AccountId>,
    ) -> laravel::Result<NewEntry> {
        let open = Boekjaar::query()
            .filter(
                Boekjaar::vereniging_id.eq(vereniging)
                    & Boekjaar::starts_on.le(self.date)
                    & Boekjaar::ends_on.ge(self.date)
                    & Boekjaar::state.eq(BoekjaarState::Open),
            )
            .exists()
            .await?;
        if !open {
            invalid!(date => "boekjaarClosed");
        }
        let choices = Choices::of(vereniging, self.date).await?;
        let (lines, differs) = match self.kind {
            BookingKind::Uit | BookingKind::In => {
                let total = match counter {
                    Some(account) if choices.accounts.contains_key(&account) => account,
                    Some(_) => invalid!(account => "account"),
                    None => choices.money(self.from, "from")?,
                };
                self.money_lines(&choices, categories, total)?
            }
            BookingKind::Overboeking => (self.transfer_lines(&choices)?, false),
            BookingKind::Memoriaal => (self.memoriaal_lines(&choices)?, false),
        };
        check_mutaties(vereniging, self.date, &lines).await?;
        let reason = self.reason.filter(|reason| !reason.trim().is_empty());
        if differs && reason.is_none() {
            invalid!(reason => "btwReason");
        }
        let entry = match NewEntry::new(self.date, self.description, lines) {
            Ok(entry) => entry,
            Err(PostingError::Unbalanced(_)) => invalid!(lines => "unbalanced"),
            Err(PostingError::Overflow(_)) => invalid!(lines => "amount"),
            Err(other) => return Err(other.into()),
        };

        Ok(match reason {
            Some(reason) if differs => entry.because(reason),
            _ => entry,
        })
    }

    /// Books each category on its side and the total against `money`, the kas or bank account. Also
    /// says whether a typed btw amount differs from its tariff by more than a cent.
    fn money_lines(
        &self,
        choices: &Choices,
        categories: Categories,
        money: AccountId,
    ) -> laravel::Result<(Vec<NewLine>, bool)> {
        let (side, own) = if self.kind == BookingKind::Uit {
            (Side::Debit, AccountKind::Lasten)
        } else {
            (Side::Credit, AccountKind::Baten)
        };
        if self.lines.is_empty() {
            invalid!(lines => "required");
        }
        let mut lines = Vec::with_capacity(self.lines.len() + 1);
        let mut balance = Balance::ZERO;
        let mut differs = false;
        for (index, line) in self.lines.iter().enumerate() {
            let kind = match choices.accounts.get(&line.account).map(|account| account.kind) {
                Some(kind) if kind == own => kind,
                Some(kind @ (AccountKind::Lasten | AccountKind::Baten)) if categories == Categories::Either => kind,
                _ => invalid!(format!("lines.{index}.account") => "category"),
            };
            let Some(amount) = line.cents.and_then(|cents| Amount::new(cents).ok()) else {
                invalid!(format!("lines.{index}.cents") => "required");
            };
            let Some(tarief) = line.btw else {
                if line.btw_cents.is_some() {
                    invalid!(format!("lines.{index}.btw") => "btw");
                }
                let booking = Signed::new(side, amount);
                balance = balance.checked_post(booking).map_err(PostingError::from)?;
                lines.push(choices.line(index, line, booking)?);
                continue;
            };
            let (rubriek, btw_account) = choices.btw(index, kind, tarief, self.date)?;
            let computed = BtwTarief::on(tarief, self.date)
                .or_abort(500)?
                .btw_in(amount)
                .map_err(PostingError::from)?;
            // NOTE: Wet OB 1968 art. 15 lid 1 onder a: the voorbelasting is "de belasting welke ...
            // in rekening is gebracht op een ... factuur", so the amount the invoice states is booked.
            let btw = match line.btw_cents.map(Amount::new) {
                Some(Ok(typed)) if typed.get() < amount.get() => typed,
                Some(_) => invalid!(format!("lines.{index}.btw_cents") => "btwAmount"),
                None => computed,
            };
            differs |= btw.get().abs_diff(computed.get()) > 1;
            let net = Amount::try_from(amount.cents().checked_sub(btw.cents()).map_err(PostingError::from)?)
                .ok()
                .or_abort(500)?;
            let booking = Signed::new(side, net);
            balance = balance.checked_post(booking).map_err(PostingError::from)?;
            let mut category = choices.line(index, line, booking)?;
            category.btw_code = Some(rubriek.to_owned());
            lines.push(category);
            if btw.get() > 0 {
                let booking = Signed::new(side, btw);
                balance = balance.checked_post(booking).map_err(PostingError::from)?;
                lines.push(NewLine {
                    account: btw_account,
                    booking,
                    kostenplaats: None,
                    subkostenplaats: None,
                    btw_code: Some(rubriek.to_owned()),
                    rgs_mutatie: None,
                    relatie: None,
                });
            }
        }
        let Some(other) = balance.side().map(Side::opposite) else {
            invalid!(lines => "required");
        };
        lines.push(NewLine {
            account: money,
            booking: Signed::new(other, balance.amount()),
            kostenplaats: None,
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        });

        Ok((lines, differs))
    }

    /// Books the amount out of one kas or bank account and into another.
    fn transfer_lines(&self, choices: &Choices) -> laravel::Result<Vec<NewLine>> {
        let from = choices.money(self.from, "from")?;
        let to = choices.money(self.to, "to")?;
        if from == to {
            invalid!(to => "sameAccount");
        }
        let Some(amount) = self.cents.and_then(|cents| Amount::new(cents).ok()) else {
            invalid!(cents => "required");
        };
        let line = |account, side| NewLine {
            account,
            booking: Signed::new(side, amount),
            kostenplaats: None,
            subkostenplaats: None,
            btw_code: None,
            rgs_mutatie: None,
            relatie: None,
        };

        Ok(vec![line(to, Side::Debit), line(from, Side::Credit)])
    }

    /// Takes each line on the side it names, with its rubriek; the entry checks the balance.
    fn memoriaal_lines(&self, choices: &Choices) -> laravel::Result<Vec<NewLine>> {
        if self.lines.len() < 2 {
            invalid!(lines => "twoLines");
        }
        self.lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let booking = match (line.debit.unwrap_or(0), line.credit.unwrap_or(0)) {
                    (debit, 0) if debit > 0 => Signed::new(Side::Debit, Amount::new(debit).map_err(|_| amount())?),
                    (0, credit) if credit > 0 => Signed::new(Side::Credit, Amount::new(credit).map_err(|_| amount())?),
                    _ => invalid!(format!("lines.{index}.debit") => "debitOrCredit"),
                };
                if !choices.accounts.contains_key(&line.account) {
                    invalid!(format!("lines.{index}.account") => "account");
                }
                let mut booked = choices.line(index, line, booking)?;
                if let Some(rubriek) = &line.rubriek {
                    booked.btw_code = Some(choices.rubriek(index, rubriek, self.date)?.to_owned());
                }
                booked.rgs_mutatie.clone_from(&line.rgs_mutatie);
                Ok(booked)
            })
            .collect()
    }
}

/// Checks the RGS mutatie code of each line that carries one: a level-5 code under the RGS code
/// its balans account has in the boekjaar of `on`. Only a memoriaal line carries one, so the
/// line's index is its index on the form.
// NOTE: RGS 3.9 (referentiegrootboekschema.nl): a level-5 mutatie code under a balans code names
// the kind of movement; the journal_line_rgs_mutatie trigger refuses any other code again.
async fn check_mutaties(vereniging: VerenigingId, on: Date, lines: &[NewLine]) -> laravel::Result<()> {
    for (index, line) in lines.iter().enumerate() {
        let Some(mutatie) = line.rgs_mutatie.as_deref() else {
            continue;
        };
        let account = line.account;
        let known = db::query!(
            "SELECT EXISTS (SELECT FROM accounts a
                              JOIN boekjaren b ON b.vereniging_id = a.vereniging_id AND {on} BETWEEN b.starts_on AND b.ends_on
                              LEFT JOIN boekjaar_accounts k ON k.vereniging_id = a.vereniging_id AND k.boekjaar_id = b.id
                                                           AND k.account_id = a.id
                              JOIN rgs_codes r ON r.version = coalesce(k.rgs_version, a.rgs_version)
                                              AND r.parent = coalesce(k.rgs_code, a.rgs_code)
                             WHERE a.vereniging_id = {vereniging} AND a.id = {account}
                               AND coalesce(k.rgs_code, a.rgs_code) LIKE 'B%' AND r.code = {mutatie} AND r.level = 5)"
        )
        .scalar::<bool>()
        .await?;
        if known != Some(true) {
            invalid!(format!("lines.{index}.rgs_mutatie") => "rgsMutatie");
        }
    }

    Ok(())
}

fn amount() -> laravel::Error {
    PostingError::NoAmount.into()
}

impl Choices {
    async fn of(vereniging: VerenigingId, on: Date) -> laravel::Result<Self> {
        let accounts = Account::bookable(vereniging, on)
            .await?
            .into_iter()
            .map(|account| (account.id, account))
            .collect();
        let kostenplaatsen = Kostenplaats::query()
            .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::active.eq(true))
            .get()
            .await?
            .into_iter()
            .map(|place| place.id)
            .collect();
        let subkostenplaatsen = if Vereniging::subkostenplaatsen(vereniging).await? {
            Subkostenplaats::query()
                .filter(Subkostenplaats::vereniging_id.eq(vereniging) & Subkostenplaats::active.eq(true))
                .get()
                .await?
                .into_iter()
                .map(|sub| (sub.id, sub.kostenplaats_id))
                .collect()
        } else {
            HashMap::new()
        };

        Ok(Self {
            accounts,
            kostenplaatsen,
            subkostenplaatsen,
            btw_plichtig: BtwStatus::plichtig_on(vereniging, on).await?,
            relaties: Relatie::query()
                .filter(Relatie::vereniging_id.eq(vereniging))
                .get()
                .await?
                .into_iter()
                .map(|relatie| relatie.id)
                .collect(),
        })
    }

    /// Finds the rubriek of a line with btw and the account its btw goes to: Te vorderen btw
    /// (rubriek 5b) for a cost, Te betalen btw (1a or 1b by tariff) for an income. Money in on a
    /// cost or out on an income books on the other side, so it lowers that rubriek.
    // NOTE: Wet OB 1968 art. 15 (voorbelasting, rubriek 5b) and art. 9 (the tariffs of rubrieken 1a
    // and 1b); the rubrieken come from the ODB form of the booking's date. A credit note is an
    // invoice (art. 34f) and lowers the voorbelasting of the period it comes in (art. 15 lid 1
    // onder a; Belastingdienst, Stichting en Vereniging Loket, "Aftrek voorbelasting"); a refund
    // lowers the maatstaf of heffing in the period it is fixed (art. 29 lid 1, 2 and 4).
    fn btw(
        &self,
        index: usize,
        kind: AccountKind,
        tarief: BtwTariefKind,
        date: Date,
    ) -> laravel::Result<(&'static str, AccountId)> {
        let field = format!("lines.{index}.btw");
        if !self.btw_plichtig || BtwTarief::on(tarief, date).is_none() {
            invalid!(field.clone() => "btw");
        }
        let (code, rgs) = match (kind, tarief) {
            (AccountKind::Lasten, _) => ("5b", "BSchBepBoo"),
            (_, BtwTariefKind::Hoog) => ("1a", "BSchBepBtw"),
            (_, BtwTariefKind::Laag) => ("1b", "BSchBepBtw"),
        };
        let Some(rubriek) = BtwForm::on(date).and_then(|form| form.rubrieken().find(|rubriek| rubriek.code == code))
        else {
            invalid!(field.clone() => "btw");
        };
        // The accounts come by number, so the first one on the RGS code takes the btw.
        let mut accounts: Vec<&Bookable> = self
            .accounts
            .values()
            .filter(|account| account.rgs_code == rgs)
            .collect();
        accounts.sort_by(|a, b| a.number.cmp(&b.number));
        let Some(account) = accounts.first() else {
            invalid!(field.clone() => "btwAccount");
        };

        Ok((rubriek.code, account.id))
    }

    /// Checks the rubriek a memoriaal line names: one of the aangifte form of `date` that a line
    /// counts in, while the vereniging is btw-plichtig.
    // NOTE: GSP OB aangifte & Suppletie 2025_3 (src/rules/btw_rubrieken.rs): rubriek 5a is the sum
    // of the btw of 1a to 4b, so no line carries it, as the btw_codes table holds.
    fn rubriek(&self, index: usize, rubriek: &str, date: Date) -> laravel::Result<&'static str> {
        let found = BtwForm::on(date).and_then(|form| form.rubrieken().find(|known| known.code == rubriek));
        match found {
            Some(known) if self.btw_plichtig && known.code != "5a" => Ok(known.code),
            _ => invalid!(format!("lines.{index}.rubriek") => "btw"),
        }
    }

    /// Finds the enabled kas or bank account the form names under `field`.
    fn money(&self, account: Option<AccountId>, field: &str) -> laravel::Result<AccountId> {
        match account.and_then(|id| self.accounts.get(&id)) {
            Some(account) if account.money => Ok(account.id),
            _ => invalid!(field.to_owned() => "moneyAccount"),
        }
    }

    /// Checks the kostenplaats and subkostenplaats of a line: only on a result account, only
    /// active ones, and a subkostenplaats only under its own kostenplaats.
    fn line(&self, index: usize, line: &BookingLine, booking: Signed) -> laravel::Result<NewLine> {
        let result = self
            .accounts
            .get(&line.account)
            .is_some_and(|account| matches!(account.kind, AccountKind::Baten | AccountKind::Lasten));
        if let Some(kostenplaats) = line.kostenplaats
            && (!result || !self.kostenplaatsen.contains(&kostenplaats))
        {
            invalid!(format!("lines.{index}.kostenplaats") => "kostenplaats");
        }
        if let Some(sub) = line.subkostenplaats
            && (line.kostenplaats.is_none() || self.subkostenplaatsen.get(&sub) != line.kostenplaats.as_ref())
        {
            invalid!(format!("lines.{index}.subkostenplaats") => "subkostenplaats");
        }
        if let Some(relatie) = line.relatie
            && (!self.relaties.contains(&relatie)
                || !self
                    .accounts
                    .get(&line.account)
                    .is_some_and(|account| relatie::holds_open_items(&account.rgs_code)))
        {
            invalid!(format!("lines.{index}.relatie") => "relatie");
        }

        Ok(NewLine {
            account: line.account,
            booking,
            kostenplaats: line.kostenplaats,
            subkostenplaats: line.subkostenplaats,
            btw_code: None,
            rgs_mutatie: None,
            relatie: line.relatie,
        })
    }
}
