// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Reads the chart of accounts, the beginbalans and the mutations of an audit file, for a
//! vereniging that switches to OpenCash.

use std::collections::{HashMap, HashSet};

use jiff::civil::Date;
use opencash_money::{Cents, scaled};

use crate::error::{ErrorKind, XafError};
use crate::model::{AccountKind, CustomerSupplier, HistoryLine, LedgerAccount, OpeningLine, RelatieOpening, VatCode};
use crate::schema::{NAMESPACE_3_2, Number, Schema};
use crate::tree::{self, El, XafElement};

/// What an audit file brings to OpenCash: its boekjaar, its chart of accounts, its beginbalans and
/// what its transactions moved on each account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The `fiscalYear` of the header.
    pub fiscal_year: String,
    /// The first day of the boekjaar.
    pub starts_on: Date,
    /// The last day of the boekjaar.
    pub ends_on: Date,
    /// The `RGSVersion`, when the file names one.
    pub rgs_version: Option<String>,
    /// The `companyName`.
    pub company_name: String,
    /// The chart of accounts, in the order of the file.
    pub accounts: Vec<LedgerAccount>,
    /// The lines of the opening balance, in the order of the file.
    pub opening: Vec<OpeningLine>,
    /// The sum of the transaction lines on each account, in the order of the chart; an account
    /// without a line is left out.
    pub movements: Vec<OpeningLine>,
    /// The btw codes of the general ledger, in the order of the file.
    pub vat_codes: Vec<VatCode>,
    /// Every transaction line, in the order of the file.
    pub history: Vec<HistoryLine>,
    /// The debiteuren and crediteuren, in the order of the file.
    pub relaties: Vec<CustomerSupplier>,
    /// What each relatie had open at the start of the boekjaar, as far as the file says.
    pub relatie_opening: Vec<RelatieOpening>,
}

/// Reads `input` after validating it against the XSD of XAF 4.0, or against the structure of
/// XAF 3.2 when its root is in the namespace of 3.2.
///
/// # Errors
///
/// Returns an [`XafError`] at the element that fails: the XML, the structure, a rule of the
/// functional specification on the accounts, the opening balance or the transactions, or an
/// administration in another currency than the euro.
pub fn read(input: &[u8]) -> Result<Imported, XafError> {
    let tree = tree::parse(input)?;
    Schema::of(&tree)
        .map_err(|error| XafError {
            location: crate::Location::default(),
            kind: ErrorKind::Malformed(error.to_string()),
        })?
        .validate(&tree)?;
    // The XSD made every required element present, so a missing one below is unreachable.
    let root = tree.root().ok_or_else(missing_root)?;
    let version = if root.namespace() == Some(NAMESPACE_3_2) {
        Version::V3_2
    } else {
        Version::V4_0
    };
    let header = required(root, "header")?;
    let company = required(root, "company")?;
    let currency = required(header, "curCode")?;
    if currency.text() != "EUR" {
        return Err(currency.error(ErrorKind::Currency));
    }

    let accounts = accounts(company, version)?;
    let vat_codes = vat_codes(company)?;
    let (relaties, mut relatie_opening) = customers(company)?;
    let opening_balance_element = company.child("openingBalance");
    let mut opening = match opening_balance_element {
        Some(opening) => opening_balance(opening, &accounts)?,
        None => Vec::new(),
    };
    if let Some(element) = opening_balance_element.filter(|_| version == Version::V3_2) {
        relatie_opening.extend(opening_subledgers(element)?);
    }
    let moved = match company.child("transactions") {
        Some(transactions) => movements(transactions, &accounts, &vat_codes, version)?,
        None => Moved::default(),
    };
    // NOTE: XAF 3.2 (2017), openingBalance: "De openingsbalans mag maar 1 keer in de Auditfile
    // worden opgenomen. OF onder het element openingsbalans of onder transactions."
    if let Some(first) = moved.opening_at {
        if opening_balance_element.is_some() {
            return Err(first.error(ErrorKind::SecondOpeningBalance));
        }
        opening = moved.opening;
        relatie_opening.extend(moved.relatie_opening);
    }

    Ok(Imported {
        fiscal_year: required(header, "fiscalYear")?.text().to_owned(),
        starts_on: date(required(header, "startDate")?)?,
        ends_on: date(required(header, "endDate")?)?,
        rgs_version: header.child("RGSVersion").map(|version| version.text().to_owned()),
        company_name: required(company, "companyName")?.text().to_owned(),
        accounts,
        opening,
        movements: moved.movements,
        vat_codes,
        history: moved.history,
        relaties,
        relatie_opening,
    })
}

/// The XAF version of a file, which names some elements differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Version {
    V4_0,
    V3_2,
}

impl Version {
    /// Returns the names of the kostenplaats and the project of a transaction line.
    // NOTE: XAF 3.2 (2017) trLine costID and projID, renamed to cost and project in XAF 4.0
    // (XMLAuditfileFinancieel_4.0_FunHie, trLine).
    const fn cost_and_project(self) -> (&'static str, &'static str) {
        match self {
            Self::V4_0 => ("cost", "project"),
            Self::V3_2 => ("costID", "projID"),
        }
    }
}

/// What the transactions moved, and for XAF 3.2 the opening balance they carry in period 0.
#[derive(Default)]
struct Moved<'t> {
    movements: Vec<OpeningLine>,
    history: Vec<HistoryLine>,
    opening: Vec<OpeningLine>,
    relatie_opening: Vec<RelatieOpening>,
    opening_at: Option<El<'t>>,
}

fn missing_root() -> XafError {
    XafError {
        location: crate::Location::default(),
        kind: ErrorKind::NotXaf,
    }
}

fn required<'t>(el: El<'t>, name: &str) -> Result<El<'t>, XafError> {
    el.child(name)
        .ok_or_else(|| el.error(ErrorKind::MissingElement(name.to_owned())))
}

/// Reads the general ledger.
// NOTE: XMLAuditfileFinancieel_4.0_FunHie, ledgerAccount: rule [0002] makes accID unique, as XAF
// 3.2 does ("Unieke grootboekrekeningcode"). Rule [0003] asks the same of RGScode, but RGS maps
// many accounts to one code, as OpenCash's default chart does, so a repeated code is read.
fn accounts(company: El<'_>, version: Version) -> Result<Vec<LedgerAccount>, XafError> {
    let Some(ledger) = company.child("generalLedger") else {
        return Ok(Vec::new());
    };
    let mut seen = HashSet::new();
    ledger
        .all("ledgerAccount")
        .map(|account| {
            let id = required(account, "accID")?;
            if !seen.insert(id.text()) {
                return Err(id.error(ErrorKind::Duplicate));
            }
            let rgs_code = match version {
                Version::V4_0 => account.child("RGScode").map(|code| code.text().to_owned()),
                Version::V3_2 => rgs_concept(account),
            };
            let kind_element = required(account, "accTp")?;
            // NOTE: XAF 3.2 (2017), accTp: code list Accounttype B Balance, M Mixed, P Profit and
            // Loss; RGS codes start with B on the balans and W on the result side.
            let kind = match (kind_element.text(), rgs_code.as_deref().and_then(|code| code.get(..1))) {
                ("B", _) | ("M", Some("B")) => AccountKind::Balance,
                ("M", Some("W")) | ("P", _) => AccountKind::ProfitAndLoss,
                _ => return Err(kind_element.error(ErrorKind::MixedAccount)),
            };
            Ok(LedgerAccount {
                id: id.text().to_owned(),
                description: required(account, "accDesc")?.text().to_owned(),
                kind,
                rgs_code,
            })
        })
        .collect()
}

/// Returns the RGS code of an XAF 3.2 account: the one concept its RGS taxonomies name.
// NOTE: XAF 3.2 (2017), taxonomy/taxoRef "Bevat RGS namespace van het conceptenschema uit de SBR
// taxonomie" and entryPoint/conceptRef "Bevat de RGS conceptnaam"; two concepts name no code.
fn rgs_concept(account: El<'_>) -> Option<String> {
    let mut found: Option<&str> = None;
    for taxonomy in account.all("taxonomy") {
        let rgs = taxonomy
            .child("taxoRef")
            .is_some_and(|reference| reference.text().starts_with("http://www.nltaxonomie.nl/rgs/"));
        for concept in taxonomy.all("entryPoint").filter_map(|entry| entry.child("conceptRef")) {
            match found {
                _ if !rgs => {}
                Some(code) if code != concept.text() => return None,
                _ => found = Some(concept.text()),
            }
        }
    }

    found.map(str::to_owned)
}

/// Reads the debiteuren and crediteuren, and what XAF 4.0 says each had open at the start of the
/// boekjaar.
// NOTE: XMLAuditfileFinancieel_4.0_FunHie, customerSupplier: rule [0001] makes custSupID unique, as
// XAF 3.2 does ("Unieke debiteuren- of crediteurennummer"); opBalDesc is the "Openstaand bedrag
// in lokale valuta bij StartDateBookingperiod" and opBalTp says whether it is debit or credit.
fn customers(company: El<'_>) -> Result<(Vec<CustomerSupplier>, Vec<RelatieOpening>), XafError> {
    let Some(customers) = company.child("customersSuppliers") else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut seen = HashSet::new();
    let (mut relaties, mut opening) = (Vec::new(), Vec::new());
    for customer in customers.all("customerSupplier") {
        let id = required(customer, "custSupID")?;
        if !seen.insert(id.text()) {
            return Err(id.error(ErrorKind::Duplicate));
        }
        if let Some(amount) = customer.child("opBalDesc") {
            let side = customer
                .child("opBalTp")
                .ok_or_else(|| customer.error(ErrorKind::MissingElement("opBalTp".to_owned())))?;
            let amount = cents(amount)?;
            opening.push(RelatieOpening {
                relatie: id.text().to_owned(),
                account: None,
                cents: if side.text() == "C" { amount.negated() } else { amount },
            });
        }
        relaties.push(CustomerSupplier {
            id: id.text().to_owned(),
            name: customer.child("custSupName").map(|name| name.text().to_owned()),
            supplier: customer.child("custSupTp").is_some_and(|kind| kind.text() == "S"),
            bank_account: customer
                .child("bankAccount")
                .and_then(|account| account.child("bankAccNr"))
                .map(|number| number.text().to_owned()),
        });
    }

    Ok((relaties, opening))
}

/// Reads what each relatie had open at the start of the boekjaar from the subledgers of an XAF 3.2
/// opening balance, on the account of the `obLine` each line names.
// NOTE: XAF 3.2 (2017), obSubledger: linesCount "Het aantal aanwezige regels" and totalDebit and
// totalCredit the sums of the lines per amntTp, as for the opening balance; obLineNr names an obLine.
fn opening_subledgers(opening: El<'_>) -> Result<Vec<RelatieOpening>, XafError> {
    let accounts: HashMap<&str, &str> = opening
        .all("obLine")
        .filter_map(|line| Some((line.child("nr")?.text(), line.child("accID")?.text())))
        .collect();
    let mut found = Vec::new();
    let Some(subledgers) = opening.child("obSubledgers") else {
        return Ok(found);
    };
    for subledger in subledgers.all("obSubledger") {
        let (mut debit, mut credit, mut count) = (Cents::ZERO, Cents::ZERO, 0_usize);
        for line in subledger.all("obSbLine") {
            let number = required(line, "obLineNr")?;
            let Some(account) = accounts.get(number.text()) else {
                return Err(number.error(ErrorKind::UnknownOpeningLine));
            };
            let amount = cents(required(line, "amnt")?)?;
            let credit_side = required(line, "amntTp")?.text() == "C";
            let total = if credit_side { &mut credit } else { &mut debit };
            *total = total
                .checked_add(amount)
                .map_err(|_| line.error(ErrorKind::AmountRange))?;
            count = count.saturating_add(1);
            if let Some(relatie) = line.child("custSupID") {
                found.push(RelatieOpening {
                    relatie: relatie.text().to_owned(),
                    account: Some((*account).to_owned()),
                    cents: if credit_side { amount.negated() } else { amount },
                });
            }
        }
        let stated = required(subledger, "linesCount")?;
        if number(stated.text()) != Some(i128::try_from(count).unwrap_or(i128::MAX)) {
            return Err(stated.error(ErrorKind::TotalMismatch));
        }
        for (name, total) in [("totalDebit", debit), ("totalCredit", credit)] {
            let stated = required(subledger, name)?;
            if cents(stated)? != total {
                return Err(stated.error(ErrorKind::TotalMismatch));
            }
        }
    }

    Ok(found)
}

/// Reads the btw codes of the general ledger.
fn vat_codes(company: El<'_>) -> Result<Vec<VatCode>, XafError> {
    let Some(codes) = company.child("vatCodes") else {
        return Ok(Vec::new());
    };
    let mut seen = HashSet::new();
    codes
        .all("vatCode")
        .map(|code| {
            let id = required(code, "vatID")?;
            if !seen.insert(id.text()) {
                return Err(id.error(ErrorKind::Duplicate));
            }
            Ok(VatCode {
                id: id.text().to_owned(),
                description: required(code, "vatDesc")?.text().to_owned(),
                to_pay: code.child("vatToPayAccID").map(|account| account.text().to_owned()),
                to_claim: code.child("vatToClaimAccID").map(|account| account.text().to_owned()),
            })
        })
        .collect()
}

/// Reads the opening balance, refused whole when it does not balance.
// NOTE: XMLAuditfileFinancieel_4.0_FunHie, openingBalance: linesCount is the number of obLines,
// rules [0004] and [0005] make totalDebit and totalCredit the sums of the amounts of the lines of
// each amntTp, and [0006] makes them equal; each line names an account of the general ledger by its accID.
fn opening_balance(opening: El<'_>, accounts: &[LedgerAccount]) -> Result<Vec<OpeningLine>, XafError> {
    let known: HashSet<&str> = accounts.iter().map(|account| account.id.as_str()).collect();
    let mut numbers = HashSet::new();
    let (mut debit, mut credit) = (Cents::ZERO, Cents::ZERO);
    let mut lines = Vec::new();
    for line in opening.all("obLine") {
        let nr = required(line, "nr")?;
        if !numbers.insert(nr.text()) {
            return Err(nr.error(ErrorKind::Duplicate));
        }
        let account = required(line, "accID")?;
        if !known.contains(account.text()) {
            return Err(account.error(ErrorKind::UnknownAccount));
        }
        let amount = cents(required(line, "amnt")?)?;
        let credit_side = required(line, "amntTp")?.text() == "C";
        let total = if credit_side { &mut credit } else { &mut debit };
        *total = total
            .checked_add(amount)
            .map_err(|_| line.error(ErrorKind::AmountRange))?;
        lines.push(OpeningLine {
            account: account.text().to_owned(),
            cents: if credit_side { amount.negated() } else { amount },
        });
    }

    let count = required(opening, "linesCount")?;
    if number(count.text()) != Some(i128::try_from(lines.len()).unwrap_or(i128::MAX)) {
        return Err(count.error(ErrorKind::TotalMismatch));
    }
    for (name, total) in [("totalDebit", debit), ("totalCredit", credit)] {
        let stated = required(opening, name)?;
        if cents(stated)? != total {
            return Err(stated.error(ErrorKind::TotalMismatch));
        }
    }
    if debit != credit {
        return Err(opening.error(ErrorKind::Unbalanced));
    }

    Ok(lines)
}

/// Reads the transaction lines and sums them per account, refused whole when a transaction or the
/// totals do not balance.
// NOTE: XMLAuditfileFinancieel_4.0_FunHie, transactions: linesCount is the number of trLines, rules
// [0007] and [0008] make totalDebit and totalCredit the sums of the lines of each amntTp, [0009]
// makes them equal and [0010] balances each transaction; XAF 3.2 states the counts and sums alike.
fn movements<'t>(
    transactions: El<'t>,
    accounts: &[LedgerAccount],
    vat_codes: &[VatCode],
    version: Version,
) -> Result<Moved<'t>, XafError> {
    let mut sums: HashMap<&str, Cents> = accounts
        .iter()
        .map(|account| (account.id.as_str(), Cents::ZERO))
        .collect();
    let mut moved = HashSet::new();
    let (mut debit, mut credit, mut count) = (Cents::ZERO, Cents::ZERO, 0_usize);
    let mut history = Vec::new();
    let (mut opening, mut relatie_opening, mut opening_at) = (Vec::new(), Vec::new(), None);
    let (cost, project) = version.cost_and_project();
    let mut journals = HashSet::new();
    // NOTE: jrnID "Unieke dagboekcode", transaction nr "Moet uniek zijn binnen het dagboek" and
    // trLine nr unique in its transaction, in XAF 4.0 and 3.2 alike; each line names an accID.
    for journal in transactions.all("journal") {
        let journal_element = required(journal, "jrnID")?;
        if !journals.insert(journal_element.text()) {
            return Err(journal_element.error(ErrorKind::Duplicate));
        }
        let journal_id = journal_element.text();
        let mut numbers = HashSet::new();
        for transaction in journal.all("transaction") {
            let nr = required(transaction, "nr")?;
            if !numbers.insert(nr.text()) {
                return Err(nr.error(ErrorKind::Duplicate));
            }
            let transaction_nr = nr.text();
            let booked_on = date(required(transaction, "trDt")?)?;
            let description = transaction.child("desc").map_or("", |desc| desc.text());
            // NOTE: XAF 3.2 (2017), transaction/periodNumber: "Indien een openingsbalans wordt
            // doorgegeven door middel van transacties, dan krijgt periode de waarde 0 (nul)."
            let opens = version == Version::V3_2 && number(required(transaction, "periodNumber")?.text()) == Some(0);
            if opens && opening_at.is_none() {
                opening_at = Some(transaction);
            }
            let first = history.len();
            let mut lines = HashSet::new();
            let mut balance = Cents::ZERO;
            for line in transaction.all("trLine") {
                let nr = required(line, "nr")?;
                if !lines.insert(nr.text()) {
                    return Err(nr.error(ErrorKind::Duplicate));
                }
                let account = required(line, "accID")?;
                let Some(sum) = sums.get_mut(account.text()) else {
                    return Err(account.error(ErrorKind::UnknownAccount));
                };
                let amount = cents(required(line, "amnt")?)?;
                let credit_side = required(line, "amntTp")?.text() == "C";
                let signed = if credit_side { amount.negated() } else { amount };
                let out_of_range = |_| line.error(ErrorKind::AmountRange);
                let total = if credit_side { &mut credit } else { &mut debit };
                *total = total.checked_add(amount).map_err(out_of_range)?;
                balance = balance.checked_add(signed).map_err(out_of_range)?;
                count = count.saturating_add(1);
                let relatie = line.child("custSupID").map(|id| id.text().to_owned());
                if opens {
                    opening.push(OpeningLine {
                        account: account.text().to_owned(),
                        cents: signed,
                    });
                    relatie_opening.extend(relatie.map(|relatie| RelatieOpening {
                        relatie,
                        account: Some(account.text().to_owned()),
                        cents: signed,
                    }));
                    continue;
                }
                *sum = sum.checked_add(signed).map_err(out_of_range)?;
                moved.insert(account.text());
                history.push(HistoryLine {
                    journal: journal_id.to_owned(),
                    transaction: transaction_nr.to_owned(),
                    booked_on,
                    description: line.child("desc").map_or(description, |desc| desc.text()).to_owned(),
                    account: account.text().to_owned(),
                    cents: signed,
                    cost: line.child(cost).map(|code| code.text().to_owned()),
                    project: line.child(project).map(|code| code.text().to_owned()),
                    vat: vat(line, vat_codes)?,
                    relatie,
                });
            }
            if balance != Cents::ZERO {
                return Err(transaction.error(ErrorKind::TransactionUnbalanced));
            }
            vat_lines(history.get_mut(first..).unwrap_or_default(), vat_codes);
        }
    }

    let stated = required(transactions, "linesCount")?;
    if number(stated.text()) != Some(i128::try_from(count).unwrap_or(i128::MAX)) {
        return Err(stated.error(ErrorKind::TotalMismatch));
    }
    for (name, total) in [("totalDebit", debit), ("totalCredit", credit)] {
        let stated = required(transactions, name)?;
        if cents(stated)? != total {
            return Err(stated.error(ErrorKind::TotalMismatch));
        }
    }
    if debit != credit {
        return Err(transactions.error(ErrorKind::Unbalanced));
    }

    let movements = accounts
        .iter()
        .filter(|account| moved.contains(account.id.as_str()))
        .map(|account| OpeningLine {
            account: account.id.clone(),
            cents: sums.get(account.id.as_str()).copied().unwrap_or(Cents::ZERO),
        })
        .collect();

    Ok(Moved {
        movements,
        history,
        opening,
        relatie_opening,
        opening_at,
    })
}

/// Reads the btw code of a line: the `vatID` of its `vat` elements, one code at most.
fn vat(line: El<'_>, codes: &[VatCode]) -> Result<Option<String>, XafError> {
    let mut found: Option<&str> = None;
    for vat in line.all("vat") {
        let id = required(vat, "vatID")?;
        if !codes.iter().any(|code| code.id == id.text()) {
            return Err(id.error(ErrorKind::UnknownVatCode));
        }
        match found {
            Some(code) if code != id.text() => return Err(id.error(ErrorKind::SecondVatCode)),
            _ => found = Some(id.text()),
        }
    }

    Ok(found.map(str::to_owned))
}

/// Gives a line on the btw account of a code that another line of the same transaction carries
/// that code too, when exactly one such code names the account.
// NOTE: XAF 4.0 XSD, vatCode: vatToPayAccID and vatToClaimAccID name the accounts of the btw owed
// and of the voorbelasting; OpenCash keeps the btw code on the btw line as well, so the
// btw overview counts the btw of the transaction (Wet OB 1968 art. 15 lid 1).
fn vat_lines(lines: &mut [HistoryLine], codes: &[VatCode]) {
    let used: Vec<&VatCode> = codes
        .iter()
        .filter(|code| lines.iter().any(|line| line.vat.as_deref() == Some(code.id.as_str())))
        .collect();
    for line in lines.iter_mut().filter(|line| line.vat.is_none()) {
        let mut matching = used.iter().filter(|code| {
            [&code.to_pay, &code.to_claim]
                .into_iter()
                .any(|account| account.as_deref() == Some(line.account.as_str()))
        });
        if let (Some(code), None) = (matching.next(), matching.next()) {
            line.vat = Some(code.id.clone());
        }
    }
}

/// Reads a `TypeAmount2decimals` as exact cents.
fn cents(el: El<'_>) -> Result<Cents, XafError> {
    let out_of_range = || el.error(ErrorKind::AmountRange);
    let number = Number::parse(el.text().trim_matches([' ', '\t', '\r', '\n'])).ok_or_else(out_of_range)?;
    let magnitude = scaled(number.integer, number.fraction, 2).ok_or_else(out_of_range)?;
    let cents = Cents::new(magnitude).map_err(|_| out_of_range())?;

    Ok(if number.negative { cents.negated() } else { cents })
}

/// Reads a `TypeNonnegativeinteger10`.
fn number(text: &str) -> Option<i128> {
    let number = Number::parse(text.trim_matches([' ', '\t', '\r', '\n']))?;
    if number.integer.is_empty() {
        return Some(0);
    }
    number.integer.parse().ok()
}

/// Reads an `xsd:date` that OpenCash can keep, a year from 1 to 9999; a time zone does not
/// change the day.
fn date(el: El<'_>) -> Result<Date, XafError> {
    el.text()
        .trim_matches([' ', '\t', '\r', '\n'])
        .get(..10)
        .and_then(|day| day.parse::<Date>().ok())
        .ok_or_else(|| el.error(ErrorKind::DateRange))
}
