// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The entries of a statement: `ReportEntry2` of camt.053.001.02 and
//! `ReportEntry10` of camt.053.001.08, with their details.

use std::collections::HashMap;

use jiff::civil::Date;

use opencash_money::Cents;

use super::value::{
    account_number, bank_amount, bic, boolean, code, credit_debit, currency_amount, date_choice, euro_amount,
    external_code, numeric, opt_text, text,
};
use crate::error::{ErrorKind, ReadError};
use crate::line_key::{FIRST_LINE_KEY_VERSION, LINE_KEY_VERSION, LineContent};
use crate::xml::{El, Element, Field, many, one, opt};
use crate::{
    AccountNumber, BankAmount, BankTransaction, BankTransactionCode, Batch, Camt053Version, CreditDebit,
    CreditorReference, DomainCode, LineKey, Party, Payment, PaymentReferences, ProprietaryCode, Remittance,
};

const CD_PRTRY: &[Field] = &[opt("Cd"), opt("Prtry")];

const ENTRY_V02: &[Field] = &[
    opt("NtryRef"),
    one("Amt"),
    one("CdtDbtInd"),
    opt("RvslInd"),
    one("Sts"),
    opt("BookgDt"),
    opt("ValDt"),
    opt("AcctSvcrRef"),
    many("Avlbty"),
    one("BkTxCd"),
    opt("ComssnWvrInd"),
    opt("AddtlInfInd"),
    opt("AmtDtls"),
    many("Chrgs"),
    opt("TechInptChanl"),
    many("Intrst"),
    many("NtryDtls"),
    opt("AddtlNtryInf"),
];
const ENTRY_V08: &[Field] = &[
    opt("NtryRef"),
    one("Amt"),
    one("CdtDbtInd"),
    opt("RvslInd"),
    one("Sts"),
    opt("BookgDt"),
    opt("ValDt"),
    opt("AcctSvcrRef"),
    many("Avlbty"),
    one("BkTxCd"),
    opt("ComssnWvrInd"),
    opt("AddtlInfInd"),
    opt("AmtDtls"),
    opt("Chrgs"),
    opt("TechInptChanl"),
    opt("Intrst"),
    opt("CardTx"),
    many("NtryDtls"),
    opt("AddtlNtryInf"),
];
const DETAILS: &[Field] = &[opt("Btch"), many("TxDtls")];
const BATCH: &[Field] = &[
    opt("MsgId"),
    opt("PmtInfId"),
    opt("NbOfTxs"),
    opt("TtlAmt"),
    opt("CdtDbtInd"),
];
const TRANSACTION_V02: &[Field] = &[
    opt("Refs"),
    opt("AmtDtls"),
    many("Avlbty"),
    opt("BkTxCd"),
    many("Chrgs"),
    many("Intrst"),
    opt("RltdPties"),
    opt("RltdAgts"),
    opt("Purp"),
    (("RltdRmtInf"), 0, 10),
    opt("RmtInf"),
    opt("RltdDts"),
    opt("RltdPric"),
    many("RltdQties"),
    opt("FinInstrmId"),
    opt("Tax"),
    opt("RtrInf"),
    opt("CorpActn"),
    opt("SfkpgAcct"),
    opt("AddtlTxInf"),
];
const TRANSACTION_V08: &[Field] = &[
    opt("Refs"),
    opt("Amt"),
    opt("CdtDbtInd"),
    opt("AmtDtls"),
    many("Avlbty"),
    opt("BkTxCd"),
    opt("Chrgs"),
    opt("Intrst"),
    opt("RltdPties"),
    opt("RltdAgts"),
    opt("LclInstrm"),
    opt("Purp"),
    (("RltdRmtInf"), 0, 10),
    opt("RmtInf"),
    opt("RltdDts"),
    opt("RltdPric"),
    many("RltdQties"),
    opt("FinInstrmId"),
    opt("Tax"),
    opt("RtrInf"),
    opt("CorpActn"),
    opt("SfkpgAcct"),
    many("CshDpst"),
    opt("CardTx"),
    opt("AddtlTxInf"),
    many("SplmtryData"),
];
const REFERENCES_V02: &[Field] = &[
    opt("MsgId"),
    opt("AcctSvcrRef"),
    opt("PmtInfId"),
    opt("InstrId"),
    opt("EndToEndId"),
    opt("TxId"),
    opt("MndtId"),
    opt("ChqNb"),
    opt("ClrSysRef"),
    opt("Prtry"),
];
const REFERENCES_V08: &[Field] = &[
    opt("MsgId"),
    opt("AcctSvcrRef"),
    opt("PmtInfId"),
    opt("InstrId"),
    opt("EndToEndId"),
    opt("UETR"),
    opt("TxId"),
    opt("MndtId"),
    opt("ChqNb"),
    opt("ClrSysRef"),
    opt("AcctOwnrTxId"),
    opt("AcctSvcrTxId"),
    opt("MktInfrstrctrTxId"),
    opt("PrcgId"),
    many("Prtry"),
];
const PARTIES: &[Field] = &[
    opt("InitgPty"),
    opt("Dbtr"),
    opt("DbtrAcct"),
    opt("UltmtDbtr"),
    opt("Cdtr"),
    opt("CdtrAcct"),
    opt("UltmtCdtr"),
    opt("TradgPty"),
    many("Prtry"),
];
const PARTY: &[Field] = &[opt("Nm"), opt("PstlAdr"), opt("Id"), opt("CtryOfRes"), opt("CtctDtls")];
const CASH_ACCOUNT_V02: &[Field] = &[one("Id"), opt("Tp"), opt("Ccy"), opt("Nm")];
const CASH_ACCOUNT_V08: &[Field] = &[one("Id"), opt("Tp"), opt("Ccy"), opt("Nm"), opt("Prxy")];
const AGENTS_V02: &[Field] = &[
    opt("DbtrAgt"),
    opt("CdtrAgt"),
    opt("IntrmyAgt1"),
    opt("IntrmyAgt2"),
    opt("IntrmyAgt3"),
    opt("RcvgAgt"),
    opt("DlvrgAgt"),
    opt("IssgAgt"),
    opt("SttlmPlc"),
    many("Prtry"),
];
const AGENTS_V08: &[Field] = &[
    opt("InstgAgt"),
    opt("InstdAgt"),
    opt("DbtrAgt"),
    opt("CdtrAgt"),
    opt("IntrmyAgt1"),
    opt("IntrmyAgt2"),
    opt("IntrmyAgt3"),
    opt("RcvgAgt"),
    opt("DlvrgAgt"),
    opt("IssgAgt"),
    opt("SttlmPlc"),
    many("Prtry"),
];
const AGENT: &[Field] = &[one("FinInstnId"), opt("BrnchId")];
const INSTITUTION_V02: &[Field] = &[opt("BIC"), opt("ClrSysMmbId"), opt("Nm"), opt("PstlAdr"), opt("Othr")];
const INSTITUTION_V08: &[Field] = &[
    opt("BICFI"),
    opt("ClrSysMmbId"),
    opt("LEI"),
    opt("Nm"),
    opt("PstlAdr"),
    opt("Othr"),
];
const REMITTANCE: &[Field] = &[many("Ustrd"), many("Strd")];
const STRUCTURED_V02: &[Field] = &[
    many("RfrdDocInf"),
    opt("RfrdDocAmt"),
    opt("CdtrRefInf"),
    opt("Invcr"),
    opt("Invcee"),
    ("AddtlRmtInf", 0, 3),
];
const STRUCTURED_V08: &[Field] = &[
    many("RfrdDocInf"),
    opt("RfrdDocAmt"),
    opt("CdtrRefInf"),
    opt("Invcr"),
    opt("Invcee"),
    opt("TaxRmt"),
    opt("GrnshmtRmt"),
    ("AddtlRmtInf", 0, 3),
];
const RETURN: &[Field] = &[opt("OrgnlBkTxCd"), opt("Orgtr"), opt("Rsn"), many("AddtlInf")];
const AMOUNT_DETAILS: &[Field] = &[
    opt("InstdAmt"),
    opt("TxAmt"),
    opt("CntrValAmt"),
    opt("AnncdPstngAmt"),
    many("PrtryAmt"),
];

/// What a line key is built on, before its ordinal.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Base {
    AccountServicer(String),
    Entry(String),
    Derived([u8; 32]),
    /// The derived digest of the first key version, counted apart.
    FirstDerived([u8; 32]),
}

/// The lines of one account seen so far in the file, per booking date and
/// key base.
pub(super) type Seen = HashMap<(Date, Base), u32>;

/// Reads one entry of the statement of `account`; `seen` counts the lines
/// of the account per booking date and key base.
pub(super) fn entry(
    el: El<'_>,
    version: Camt053Version,
    account: &AccountNumber,
    seen: &mut Seen,
) -> Result<BankTransaction, ReadError> {
    let v08 = version == Camt053Version::V08;
    let fields = el.fields(if v08 { ENTRY_V08 } else { ENTRY_V02 })?;
    let status = fields.one("Sts")?;
    let booked = if v08 {
        let chosen = status.choice(CD_PRTRY)?;
        let value = if chosen.name() == "Cd" {
            external_code(chosen)?
        } else {
            text(chosen, 35)?
        };
        value == "BOOK"
    } else {
        code(status, &["BOOK", "PDNG", "INFO"])? == "BOOK"
    };
    // NOTE: BVN IG camt.053 v2.0 section 8 and the ABN AMRO addendum v1.5 section
    // 1.4: a statement reports booked entries only.
    if !booked {
        return Err(el.error(ErrorKind::NotBooked));
    }
    let amount = bank_amount(fields.one("Amt")?, fields.one("CdtDbtInd")?)?;
    let reversal = fields
        .opt("RvslInd")
        .map(|indicator| reversal_indicator(indicator, account))
        .transpose()?
        .unwrap_or(false);
    let booking_date = fields
        .opt("BookgDt")
        .map(date_choice)
        .transpose()?
        .ok_or_else(|| el.error(ErrorKind::NoBookingDate))?;
    let value_date = fields.opt("ValDt").map(date_choice).transpose()?;
    let entry_reference = opt_text(fields.opt("NtryRef"), 35)?;
    let account_servicer_reference = opt_text(fields.opt("AcctSvcrRef"), 35)?;
    let code = transaction_code(fields.one("BkTxCd")?)?;
    let additional_info = opt_text(fields.opt("AddtlNtryInf"), 500)?;
    let mut batches = Vec::new();
    let mut payments = Vec::new();
    let mut batch_totals = Some(Cents::ZERO);
    for details in fields.all("NtryDtls") {
        let details_fields = details.fields(DETAILS)?;
        let transactions = details_fields
            .all("TxDtls")
            .iter()
            .map(|&transaction| payment(transaction, version, amount.direction))
            .collect::<Result<Vec<_>, _>>()?;
        let batch = details_fields
            .opt("Btch")
            .map(|batch| read_batch(batch, amount, &transactions))
            .transpose()?;
        batch_totals = match (batch_totals, batch.as_ref().and_then(|batch| batch.total)) {
            (Some(sum), Some(total)) => Some(
                sum.checked_add(total.cents())
                    .map_err(|_| details.error(ErrorKind::Overflow))?,
            ),
            _ => None,
        };
        batches.extend(batch);
        payments.extend(transactions);
    }
    // NOTE: BVN IG camt.053 v2.0 section 8: the batch total is the amount booked.
    if !batches.is_empty() && batch_totals.is_some_and(|sum| sum != amount.cents()) {
        return Err(el.error(ErrorKind::BatchMismatch));
    }
    // NOTE: ASN Bank, SNS and RegioBank camt.053 descriptions, item 2.77: NtryRef is a "Uniek
    // volgnummer t.b.v. sortering" that may start again in every file, so it never keys a line
    // there (owner, #21).
    let stable_entry_reference = entry_reference.as_ref().filter(|_| !at_de_volksbank(account));
    let mut first_version_key = None;
    let base = match (&account_servicer_reference, stable_entry_reference) {
        (Some(reference), _) => Base::AccountServicer(reference.clone()),
        (None, Some(reference)) => Base::Entry(reference.clone()),
        (None, None) => {
            let content = LineContent {
                account,
                booking_date,
                value_date,
                amount,
                reversal,
                code: &code,
                payments: &payments,
                additional_info: additional_info.as_deref(),
            };
            let first = content.digest(FIRST_LINE_KEY_VERSION);
            let count = seen.entry((booking_date, Base::FirstDerived(first))).or_insert(0);
            *count = count.saturating_add(1);
            first_version_key = Some(LineKey::Derived {
                digest: first,
                ordinal: *count,
            });
            Base::Derived(content.digest(LINE_KEY_VERSION))
        }
    };
    let count = seen.entry((booking_date, base.clone())).or_insert(0);
    *count = count.saturating_add(1);
    let ordinal = *count;
    let key = match base {
        Base::AccountServicer(reference) => LineKey::AccountServicer { reference, ordinal },
        Base::Entry(reference) => LineKey::Entry { reference, ordinal },
        Base::Derived(digest) | Base::FirstDerived(digest) => LineKey::Derived { digest, ordinal },
    };
    Ok(BankTransaction {
        key,
        first_version_key,
        amount,
        reversal,
        booking_date,
        value_date,
        account_servicer_reference,
        entry_reference,
        code,
        batches,
        payments,
        additional_info,
    })
}

/// Reads a batch and checks it against its entry and the payments of its
/// entry details.
fn read_batch(el: El<'_>, entry: BankAmount, payments: &[Payment]) -> Result<Batch, ReadError> {
    let fields = el.fields(BATCH)?;
    let count = fields.opt("NbOfTxs").map(|count| numeric(count, 15)).transpose()?;
    let direction = fields.opt("CdtDbtInd").map(credit_debit).transpose()?;
    if direction.is_some_and(|direction| direction != entry.direction) {
        return Err(el.error(ErrorKind::BatchMismatch));
    }
    let total = match fields.opt("TtlAmt") {
        Some(total) => {
            let (currency, amount) = currency_amount(total)?;
            if currency != "EUR" {
                return Err(total.error(ErrorKind::BatchMismatch));
            }
            Some(BankAmount {
                amount,
                direction: entry.direction,
            })
        }
        None => None,
    };
    // NOTE: Rabobank CAMT.053 v1.5.4 item 2.142 reports a batch booking with one
    // TxDtls about the batch, without an amount; only payments that carry an
    // amount are counted and summed against the batch.
    let amounts = payments
        .iter()
        .map(|payment| payment.amount)
        .collect::<Option<Vec<_>>>();
    if let Some(amounts) = amounts.filter(|amounts| !amounts.is_empty()) {
        let reported = u64::try_from(amounts.len()).unwrap_or(u64::MAX);
        if count.is_some_and(|count| count != reported) {
            return Err(el.error(ErrorKind::BatchMismatch));
        }
        let sum = amounts
            .iter()
            .try_fold(Cents::ZERO, |sum, amount| sum.checked_add(amount.cents()))
            .map_err(|_| el.error(ErrorKind::Overflow))?;
        if total.is_some_and(|total| sum != total.cents()) {
            return Err(el.error(ErrorKind::BatchMismatch));
        }
    }
    Ok(Batch {
        message_id: opt_text(fields.opt("MsgId"), 35)?,
        payment_information_id: opt_text(fields.opt("PmtInfId"), 35)?,
        count,
        total,
    })
}

/// Reads one `TxDtls`; a payment without its own direction takes the
/// entry's.
fn payment(el: El<'_>, version: Camt053Version, entry: CreditDebit) -> Result<Payment, ReadError> {
    let v08 = version == Camt053Version::V08;
    let fields = el.fields(if v08 { TRANSACTION_V08 } else { TRANSACTION_V02 })?;
    let direction = fields.opt("CdtDbtInd").map(credit_debit).transpose()?.unwrap_or(entry);
    let own_amount = fields.opt("Amt").map(euro_amount).transpose()?;
    let detailed_amount = match fields.opt("AmtDtls") {
        Some(details) => transaction_amount(details)?,
        None => None,
    };
    let amount = own_amount
        .or(detailed_amount)
        .map(|amount| BankAmount { amount, direction });
    let mut payment = Payment {
        amount,
        references: fields
            .opt("Refs")
            .map(|refs| references(refs, v08))
            .transpose()?
            .unwrap_or_default(),
        code: fields.opt("BkTxCd").map(transaction_code).transpose()?,
        remittance: fields
            .opt("RmtInf")
            .map(|remittance| read_remittance(remittance, v08))
            .transpose()?
            .unwrap_or_default(),
        additional_info: opt_text(fields.opt("AddtlTxInf"), 500)?,
        ..Payment::default()
    };
    if let Some(parties) = fields.opt("RltdPties") {
        let parties = parties.fields(PARTIES)?;
        let account = |name| parties.opt(name).map(|account| cash_account(account, v08)).transpose();
        payment.debtor = with_account(
            parties.opt("Dbtr").map(|party| read_party(party, v08)).transpose()?,
            account("DbtrAcct")?,
        );
        payment.creditor = with_account(
            parties.opt("Cdtr").map(|party| read_party(party, v08)).transpose()?,
            account("CdtrAcct")?,
        );
        payment.ultimate_debtor = parties
            .opt("UltmtDbtr")
            .map(|party| read_party(party, v08))
            .transpose()?;
        payment.ultimate_creditor = parties
            .opt("UltmtCdtr")
            .map(|party| read_party(party, v08))
            .transpose()?;
    }
    if let Some(agents) = fields.opt("RltdAgts") {
        let agents = agents.fields(if v08 { AGENTS_V08 } else { AGENTS_V02 })?;
        if let Some(bic) = agents
            .opt("DbtrAgt")
            .map(|agent| agent_bic(agent, v08))
            .transpose()?
            .flatten()
        {
            payment.debtor.get_or_insert_with(Party::default).bic = Some(bic);
        }
        if let Some(bic) = agents
            .opt("CdtrAgt")
            .map(|agent| agent_bic(agent, v08))
            .transpose()?
            .flatten()
        {
            payment.creditor.get_or_insert_with(Party::default).bic = Some(bic);
        }
    }
    if let Some(reason) = fields.opt("RtrInf").map(|info| info.fields(RETURN)).transpose()? {
        payment.return_reason = reason.opt("Rsn").map(code_or_proprietary).transpose()?;
    }
    Ok(payment)
}

/// Returns the euro amount of `AmtDtls/TxAmt`; an amount in another currency
/// is left out, as it is not what the account booked.
fn transaction_amount(el: El<'_>) -> Result<Option<opencash_money::Amount>, ReadError> {
    let fields = el.fields(AMOUNT_DETAILS)?;
    let Some(transaction) = fields.opt("TxAmt") else {
        return Ok(None);
    };
    let amount = transaction.fields(&[one("Amt"), opt("CcyXchg")])?.one("Amt")?;
    let (currency, amount) = currency_amount(amount)?;
    Ok((currency == "EUR").then_some(amount))
}

fn references(el: El<'_>, v08: bool) -> Result<PaymentReferences, ReadError> {
    let fields = el.fields(if v08 { REFERENCES_V08 } else { REFERENCES_V02 })?;
    Ok(PaymentReferences {
        account_servicer_reference: opt_text(fields.opt("AcctSvcrRef"), 35)?,
        payment_information_id: opt_text(fields.opt("PmtInfId"), 35)?,
        instruction_id: opt_text(fields.opt("InstrId"), 35)?,
        end_to_end_id: opt_text(fields.opt("EndToEndId"), 35)?,
        mandate_id: opt_text(fields.opt("MndtId"), 35)?,
    })
}

/// Reads a `BankTransactionCodeStructure4`.
pub(super) fn transaction_code(el: El<'_>) -> Result<BankTransactionCode, ReadError> {
    let fields = el.fields(&[opt("Domn"), opt("Prtry")])?;
    let domain = match fields.opt("Domn") {
        Some(domain) => {
            let domain = domain.fields(&[one("Cd"), one("Fmly")])?;
            let family = domain.one("Fmly")?.fields(&[one("Cd"), one("SubFmlyCd")])?;
            Some(DomainCode {
                domain: external_code(domain.one("Cd")?)?,
                family: external_code(family.one("Cd")?)?,
                sub_family: external_code(family.one("SubFmlyCd")?)?,
            })
        }
        None => None,
    };
    let proprietary = match fields.opt("Prtry") {
        Some(proprietary) => {
            let proprietary = proprietary.fields(&[one("Cd"), opt("Issr")])?;
            Some(ProprietaryCode {
                code: text(proprietary.one("Cd")?, 35)?,
                issuer: opt_text(proprietary.opt("Issr"), 35)?,
            })
        }
        None => None,
    };
    Ok(BankTransactionCode { domain, proprietary })
}

/// Reads a `PartyIdentification32`, or a `Party40Choice` of a party or an
/// agent in camt.053.001.08.
fn read_party(el: El<'_>, v08: bool) -> Result<Party, ReadError> {
    let party = if v08 {
        let chosen = el.choice(&[opt("Pty"), opt("Agt")])?;
        if chosen.name() == "Agt" {
            let agent = chosen.fields(AGENT)?;
            let institution = agent.one("FinInstnId")?.fields(INSTITUTION_V08)?;
            return Ok(Party {
                name: opt_text(institution.opt("Nm"), 140)?,
                account: None,
                bic: institution.opt("BICFI").map(|bic_el| bic(bic_el, true)).transpose()?,
            });
        }
        chosen
    } else {
        el
    };
    let fields = party.fields(PARTY)?;
    Ok(Party {
        name: opt_text(fields.opt("Nm"), 140)?,
        ..Party::default()
    })
}

fn with_account(party: Option<Party>, account: Option<AccountNumber>) -> Option<Party> {
    match (party, account) {
        (party, None) => party,
        (party, Some(account)) => Some(Party {
            account: Some(account),
            ..party.unwrap_or_default()
        }),
    }
}

/// Reads a `CashAccount16` or `CashAccount38` of a counterparty; its
/// currency is not checked, as a counterparty may hold any.
fn cash_account(el: El<'_>, v08: bool) -> Result<AccountNumber, ReadError> {
    let fields = el.fields(if v08 { CASH_ACCOUNT_V08 } else { CASH_ACCOUNT_V02 })?;
    opt_text(fields.opt("Nm"), 70)?;
    account_number(fields.one("Id")?)
}

fn agent_bic(el: El<'_>, v08: bool) -> Result<Option<String>, ReadError> {
    let agent = el.fields(AGENT)?;
    let institution = agent
        .one("FinInstnId")?
        .fields(if v08 { INSTITUTION_V08 } else { INSTITUTION_V02 })?;
    institution
        .opt(if v08 { "BICFI" } else { "BIC" })
        .map(|bic_el| bic(bic_el, v08))
        .transpose()
}

fn read_remittance(el: El<'_>, v08: bool) -> Result<Remittance, ReadError> {
    let fields = el.fields(REMITTANCE)?;
    let unstructured = fields
        .all("Ustrd")
        .iter()
        .map(|&line| text(line, 140))
        .collect::<Result<_, _>>()?;
    let mut structured = Vec::new();
    for &part in fields.all("Strd") {
        let part = part.fields(if v08 { STRUCTURED_V08 } else { STRUCTURED_V02 })?;
        let Some(reference) = part.opt("CdtrRefInf") else {
            continue;
        };
        let reference = reference.fields(&[opt("Tp"), opt("Ref")])?;
        let (kind, issuer) = match reference.opt("Tp") {
            Some(kind) => {
                let kind = kind.fields(&[one("CdOrPrtry"), opt("Issr")])?;
                let chosen = kind.one("CdOrPrtry")?.choice(CD_PRTRY)?;
                let code_value = if chosen.name() == "Cd" {
                    code(chosen, &["RADM", "RPIN", "FXDR", "DISP", "PUOR", "SCOR"])?.to_owned()
                } else {
                    text(chosen, 35)?
                };
                (Some(code_value), opt_text(kind.opt("Issr"), 35)?)
            }
            None => (None, None),
        };
        if let Some(value) = opt_text(reference.opt("Ref"), 35)? {
            structured.push(CreditorReference {
                reference: value,
                kind,
                issuer,
            });
        }
    }
    Ok(Remittance {
        unstructured,
        structured,
    })
}

/// Reads a choice of an external code or a proprietary text.
fn code_or_proprietary(el: El<'_>) -> Result<String, ReadError> {
    let chosen = el.choice(CD_PRTRY)?;
    if chosen.name() == "Cd" {
        external_code(chosen)
    } else {
        text(chosen, 35)
    }
}

/// Reads `RvslInd`, an `xs:boolean`, or the `YES` de Volksbank writes for a reversal.
fn reversal_indicator(el: El<'_>, account: &AccountNumber) -> Result<bool, ReadError> {
    // NOTE: ASN Bank, SNS and RegioBank camt.053 descriptions, item 2.80: "YES in het geval van
    // Return/Refund/Reversal/Recall", where the camt.053.001.02 XSD types RvslInd as xs:boolean.
    // Only that value, and only on an account of de Volksbank, is taken besides the schema's (#38).
    if at_de_volksbank(account) && el.value()? == "YES" {
        return Ok(true);
    }
    boolean(el)
}

/// Returns whether the account is at de Volksbank (ASN Bank, SNS, RegioBank).
fn at_de_volksbank(account: &AccountNumber) -> bool {
    // NOTE: the bank code is characters 5 to 8 of a Dutch IBAN.
    match account {
        AccountNumber::Iban(iban) => {
            iban.as_str().starts_with("NL") && matches!(iban.as_str().get(4..8), Some("ASNB" | "SNSB" | "RBRB"))
        }
        AccountNumber::Other { .. } => false,
    }
}
