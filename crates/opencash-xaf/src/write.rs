// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Writes a boekjaar as an XML Auditfile Financieel 4.0.

use std::fmt::Write as _;

use jiff::civil::Date;
use opencash_money::{Balance, Cents, Side, Signed};
use quick_xml::escape::escape;

use crate::error::{ErrorKind, Location, XafError};
use crate::model::{AccountKind, FiscalYear, LedgerAccount, OpeningLine, Transaction};
use crate::schema::{NAMESPACE, Schema};
use crate::tree::Tree;

/// A boekjaar to write: the header, the vereniging, the chart of accounts, the beginbalans and
/// the entries, which all go into one memoriaal journal.
#[derive(Debug, Clone)]
pub struct Auditfile {
    /// The boekjaar.
    pub fiscal_year: FiscalYear,
    /// The day the file is written.
    pub created_on: Date,
    /// The version of OpenCash that writes it.
    pub software_version: String,
    /// The RGS version the accounts use, such as `3.9`.
    pub rgs_version: String,
    /// The name of the vereniging.
    pub company_name: String,
    /// The KvK number, when the vereniging has one.
    pub commerce_nr: Option<String>,
    /// The btw identification number, empty when there is none.
    pub tax_reg_ident: String,
    /// The chart of accounts.
    pub accounts: Vec<LedgerAccount>,
    /// The saldo of each account at the start of the boekjaar.
    pub opening: Vec<OpeningLine>,
    /// The entries of the boekjaar, the beginbalans not among them.
    pub transactions: Vec<Transaction>,
}

/// The longest `companyName` and `accDesc`, `TypeString255`.
const NAME_CHARS: usize = 255;
/// The longest `docRef`, `TypeString255`.
const DOC_REF_CHARS: usize = 255;

impl Auditfile {
    /// Writes the audit file and validates it against the XSD.
    ///
    /// # Errors
    ///
    /// Returns an [`XafError`] when the result does not validate, such as a name with a
    /// character XML does not allow, or an amount the totals cannot hold.
    pub fn to_xml(&self) -> Result<String, XafError> {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        let _ = writeln!(out, "<auditfile xmlns=\"{NAMESPACE}\">");
        out.push_str("<header>");
        text(&mut out, "fiscalYear", &self.fiscal_year.label());
        text(&mut out, "startDate", &self.fiscal_year.starts_on().to_string());
        text(&mut out, "endDate", &self.fiscal_year.ends_on().to_string());
        text(&mut out, "curCode", "EUR");
        text(&mut out, "dateCreated", &self.created_on.to_string());
        text(&mut out, "softwareDesc", "OpenCash");
        text(&mut out, "softwareVersion", &self.software_version);
        text(&mut out, "RGSVersion", &self.rgs_version);
        out.push_str("</header>\n<company>");
        if let Some(commerce_nr) = &self.commerce_nr {
            text(&mut out, "Commercenr", commerce_nr);
        }
        text(&mut out, "companyName", truncated(&self.company_name, NAME_CHARS));
        // NOTE: XMLAuditfileFinancieel_4.0_FunHie, company/taxRegistrationCountry: the country of
        // establishment; OpenCash serves Dutch verenigingen only.
        text(&mut out, "taxRegistrationCountry", "NL");
        text(&mut out, "taxRegIdent", &self.tax_reg_ident);
        self.general_ledger(&mut out);
        self.periods(&mut out);
        self.opening_balance(&mut out)?;
        self.transactions(&mut out)?;
        out.push_str("</company>\n</auditfile>\n");

        let tree = Tree::parse(out.as_bytes())?;
        Schema::xaf()
            .map_err(|error| XafError {
                location: Location::default(),
                kind: ErrorKind::Malformed(error.to_string()),
            })?
            .validate(&tree)?;
        Ok(out)
    }

    fn general_ledger(&self, out: &mut String) {
        if self.accounts.is_empty() {
            return;
        }
        out.push_str("\n<generalLedger>");
        for account in &self.accounts {
            out.push_str("\n<ledgerAccount>");
            text(out, "accID", &account.id);
            text(out, "accDesc", truncated(&account.description, NAME_CHARS));
            let kind = match account.kind {
                AccountKind::Balance => "B",
                AccountKind::ProfitAndLoss => "P",
            };
            text(out, "accTp", kind);
            if let Some(code) = &account.rgs_code {
                text(out, "RGScode", code);
            }
            out.push_str("</ledgerAccount>");
        }
        out.push_str("\n</generalLedger>");
    }

    fn periods(&self, out: &mut String) {
        out.push_str("\n<periods>");
        for (number, from, to) in self.fiscal_year.periods() {
            out.push_str("\n<period>");
            text(out, "periodNumber", &number.to_string());
            text(out, "startDatePeriod", &from.to_string());
            text(out, "endDatePeriod", &to.to_string());
            out.push_str("</period>");
        }
        out.push_str("\n</periods>");
    }

    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, openingBalance: the beginbalans goes here and never
    // under transactions; rules [0004] to [0006] make its totals the sums of its lines, and equal.
    fn opening_balance(&self, out: &mut String) -> Result<(), XafError> {
        let lines: Vec<_> = self.opening.iter().filter(|line| line.cents != Cents::ZERO).collect();
        let (debit, credit) = totals(lines.iter().map(|line| line.cents))?;
        out.push_str("\n<openingBalance>");
        text(out, "linesCount", &lines.len().to_string());
        text(out, "totalDebit", &decimal(debit));
        text(out, "totalCredit", &decimal(credit));
        for (nr, line) in (1_usize..).zip(lines) {
            out.push_str("\n<obLine>");
            text(out, "nr", &nr.to_string());
            text(out, "accID", &line.account);
            amount(out, line.cents);
            out.push_str("</obLine>");
        }
        out.push_str("\n</openingBalance>");
        Ok(())
    }

    // NOTE: XMLAuditfileFinancieel_4.0_FunHie, transactions: rules [0007] to [0009] make the totals
    // the sums of all lines, and [0010] balances each transaction, which every journal entry of
    // OpenCash does.
    fn transactions(&self, out: &mut String) -> Result<(), XafError> {
        let lines = self.transactions.iter().flat_map(|transaction| &transaction.lines);
        let count = lines.clone().count();
        let (debit, credit) = totals(lines.map(|line| line.cents))?;
        out.push_str("\n<transactions>");
        text(out, "linesCount", &count.to_string());
        text(out, "totalDebit", &decimal(debit));
        text(out, "totalCredit", &decimal(credit));
        out.push_str("\n<journal>");
        text(out, "jrnID", "M");
        text(out, "desc", "Memoriaal");
        text(out, "jrnTp", "M");
        for transaction in &self.transactions {
            let period = self
                .fiscal_year
                .period_of(transaction.booked_on)
                .ok_or_else(|| XafError {
                    location: Location::default(),
                    kind: ErrorKind::DateRange,
                })?;
            out.push_str("\n<transaction>");
            text(out, "nr", &transaction.nr);
            text(out, "desc", &transaction.description);
            text(out, "periodNumber", &period.to_string());
            text(out, "trDt", &transaction.booked_on.to_string());
            text(out, "Source", "OpenCash");
            text(out, "User", &transaction.user);
            for (nr, line) in (1_usize..).zip(&transaction.lines) {
                out.push_str("\n<trLine>");
                text(out, "nr", &nr.to_string());
                text(out, "accID", &line.account);
                text(out, "docRef", truncated(&transaction.doc_ref, DOC_REF_CHARS));
                text(out, "effDate", &transaction.booked_on.to_string());
                amount(out, line.cents);
                if let Some(cost) = &line.cost {
                    text(out, "cost", cost);
                }
                if let Some(project) = &line.project {
                    text(out, "project", project);
                }
                out.push_str("</trLine>");
            }
            out.push_str("</transaction>");
        }
        out.push_str("\n</journal>\n</transactions>");
        Ok(())
    }
}

/// Writes `<name>value</name>` with the value escaped.
fn text(out: &mut String, name: &str, value: &str) {
    let _ = write!(out, "<{name}>{}</{name}>", escape(value));
}

/// Writes the size of `cents` as `amnt` and its side, `D` or `C`, as `amntTp`.
fn amount(out: &mut String, cents: Cents) {
    text(out, "amnt", &decimal(cents.magnitude().cents()));
    text(out, "amntTp", if cents.get() < 0 { "C" } else { "D" });
}

/// Returns the debit and credit totals of `amounts`.
fn totals(amounts: impl Iterator<Item = Cents>) -> Result<(Cents, Cents), XafError> {
    let overflow = || XafError {
        location: Location::default(),
        kind: ErrorKind::AmountRange,
    };
    let (mut debit, mut credit) = (Balance::ZERO, Balance::ZERO);
    for cents in amounts {
        let side = if cents.get() < 0 { Side::Credit } else { Side::Debit };
        let booking = Signed::new(Side::Debit, cents.magnitude());
        match side {
            Side::Debit => debit = debit.checked_post(booking).map_err(|_| overflow())?,
            Side::Credit => credit = credit.checked_post(booking).map_err(|_| overflow())?,
        }
    }
    Ok((debit.cents(), credit.cents()))
}

/// Returns `cents` as euros with two decimals and a point, `-12.05` for -1205.
// NOTE: XMLAuditfileFinancieelVersie_4.0_Toelichting section 3.6: a decimal with a point as the
// decimal mark, without thousands separators or spaces.
pub(crate) fn decimal(cents: Cents) -> String {
    let magnitude = cents.magnitude().get();
    let sign = if cents.get() < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}

/// Returns at most `chars` characters of `text`.
fn truncated(text: &str, chars: usize) -> &str {
    text.char_indices()
        .nth(chars)
        .map_or(text, |(end, _)| text.get(..end).unwrap_or(text))
}
