// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The SEPA credit transfer file (pain.001) a vereniging uploads at its bank.
//!
//! The file follows the EPC SCT Customer-to-PSP Implementation Guidelines
//! 2025 v1.0 (EPC132-08) with the Dutch usage rules of the Betaalvereniging
//! NL IG SEPA Credit Transfer 2023 v1.0, in the pain.001 version the bank of
//! the paying account describes ([`Pain001Version::of_bank`]).

use std::fmt::Write as _;

use jiff::civil::{Date, DateTime};
use opencash_money::{Amount, Cents};
use thiserror::Error;

use crate::Iban;

/// A pain.001 version a bank takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pain001Version {
    /// pain.001.001.03 (CustomerCreditTransferInitiationV03).
    V03,
    /// pain.001.001.09 (CustomerCreditTransferInitiationV09).
    V09,
}

impl Pain001Version {
    /// The version the bank of `account` describes for the file its business banking takes, or
    /// `None` for a bank without a published description.
    // NOTE: each bank's own description (docs/specs/payment-formats/PROVENANCE.md), keyed on the
    // bank code of a Dutch IBAN: ABN AMRO addendum pain.001.001.09 (July 2023); ING OneXML usage
    // guide 5.3, 1.2, for InsideBusiness Payments: pain.001.001.09; Rabobank Generic Payment File
    // 1.9.3, 1 and 1.1, for Rabobank Internetbankieren (Professional) and Rabo Business Banking:
    // pain.001.001.03; de Volksbank publishes the NL IG SCT 2023 (pain.001.001.09) as RegioBank's,
    // and ASN Bank, SNS and RegioBank are its brands on one platform. Triodos, bunq, Knab and Qonto
    // publish none.
    #[must_use]
    pub fn of_bank(account: &Iban) -> Option<Self> {
        let iban = account.as_str();
        if !iban.starts_with("NL") {
            return None;
        }
        match iban.get(4..8)? {
            "ABNA" | "INGB" | "ASNB" | "SNSB" | "RBRB" => Some(Self::V09),
            "RABO" => Some(Self::V03),
            _ => None,
        }
    }

    /// The XML namespace of the version.
    const fn namespace(self) -> &'static str {
        match self {
            Self::V03 => "urn:iso:std:iso:20022:tech:xsd:pain.001.001.03",
            Self::V09 => "urn:iso:std:iso:20022:tech:xsd:pain.001.001.09",
        }
    }
}

/// The largest amount of one transfer, in cents.
// NOTE: EPC132-08 2025 v1.0, 2.95 Instructed Amount: "0.01 or more and 999999999.99 or less".
const MAX_CENTS: i64 = 99_999_999_999;

/// The payments of one file, all from one account of the debtor.
#[derive(Debug)]
pub struct CreditTransfers<'a> {
    /// The pain.001 version to write.
    pub version: Pain001Version,
    /// The message and payment information identification, unique per debtor.
    pub message_id: &'a str,
    /// When the file was made, in the debtor's local time.
    pub created_at: DateTime,
    /// The day the bank executes the transfers.
    pub execution_date: Date,
    /// The account holder that pays, also the initiating party.
    pub debtor_name: &'a str,
    /// The account that pays.
    pub debtor_iban: &'a Iban,
    /// The transfers, at least one.
    pub transfers: &'a [CreditTransfer<'a>],
}

/// One payment to one creditor.
#[derive(Debug)]
pub struct CreditTransfer<'a> {
    /// The end-to-end identification the creditor's statement shows.
    pub end_to_end_id: &'a str,
    /// The amount, at least one cent.
    pub amount: Amount,
    /// The account holder that receives it.
    pub creditor_name: &'a str,
    /// The account that receives it.
    pub creditor_iban: &'a Iban,
    /// The unstructured remittance information; empty sends none.
    pub remittance: &'a str,
}

/// Why no file is written. The message never holds a name, IBAN or amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Pain001Error {
    /// The file holds no transfer.
    #[error("a payment file holds at least one transfer")]
    NoTransfers,
    /// An amount is below one cent or above 999 999 999.99 euro.
    #[error("an amount is outside 0.01 to 999999999.99 euro")]
    Amount,
    /// The total leaves the range of cents.
    #[error("the total of the transfers overflows")]
    Total,
    /// An identification is empty, longer than 35, outside the Latin
    /// character set, or starts or ends with a slash or holds two.
    #[error("an identification is not a SEPA reference")]
    Identifier,
    /// A name holds nothing of the Latin character set.
    #[error("a name is empty in the SEPA character set")]
    Name,
}

/// Writes the pain.001 file of `file` in its version: one payment information block,
/// booked per transfer, with its control sums.
///
/// Names and remittance information are brought to the SEPA Latin character
/// set and cut to their SEPA length.
///
/// # Errors
///
/// Returns a [`Pain001Error`] for a file without transfers, an amount out of
/// range, an identification that is no SEPA reference or an empty name.
pub fn write_pain001(file: &CreditTransfers<'_>) -> Result<String, Pain001Error> {
    if file.transfers.is_empty() {
        return Err(Pain001Error::NoTransfers);
    }
    let message_id = reference(file.message_id)?;
    // NOTE: EPC132-08 2025 v1.0, 1.7 and 2.22: a name is limited to 70 characters.
    let debtor = name(file.debtor_name, 70)?;
    let mut total = Cents::ZERO;
    for transfer in file.transfers {
        if !(1..=MAX_CENTS).contains(&transfer.amount.get()) {
            return Err(Pain001Error::Amount);
        }
        total = total
            .checked_add(transfer.amount.cents())
            .map_err(|_| Pain001Error::Total)?;
    }
    let count = file.transfers.len();
    let total = decimal(total.get());

    let mut xml = String::with_capacity(count.saturating_mul(640).saturating_add(1_200));
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = write!(
        xml,
        "<Document xmlns=\"{}\"><CstmrCdtTrfInitn>",
        file.version.namespace()
    );
    let _ = write!(
        xml,
        "<GrpHdr><MsgId>{message_id}</MsgId><CreDtTm>{}</CreDtTm><NbOfTxs>{count}</NbOfTxs>\
         <CtrlSum>{total}</CtrlSum><InitgPty><Nm>{debtor}</Nm></InitgPty></GrpHdr>",
        file.created_at.strftime("%Y-%m-%dT%H:%M:%S"),
    );
    // NOTE: EPC132-08 2025 v1.0, 2.3: BtchBookg false asks a booking per transaction, so each
    // repayment is its own line on the vereniging's statement and closes its declaratie there.
    let _ = write!(
        xml,
        "<PmtInf><PmtInfId>{message_id}</PmtInfId><PmtMtd>TRF</PmtMtd><BtchBookg>false</BtchBookg>\
         <NbOfTxs>{count}</NbOfTxs><CtrlSum>{total}</CtrlSum>\
         <PmtTpInf><SvcLvl><Cd>SEPA</Cd></SvcLvl></PmtTpInf>",
    );
    // NOTE: pain.001.001.03 types RequestedExecutionDate as an ISODate; pain.001.001.09 as the
    // DateAndDateTime2Choice, whose Date EPC132-08 2025 v1.0, 2.17 to 2.19 asks.
    match file.version {
        Pain001Version::V03 => write!(xml, "<ReqdExctnDt>{}</ReqdExctnDt>", file.execution_date),
        Pain001Version::V09 => write!(xml, "<ReqdExctnDt><Dt>{}</Dt></ReqdExctnDt>", file.execution_date),
    }
    .ok();
    let _ = write!(
        xml,
        "<Dbtr><Nm>{debtor}</Nm></Dbtr><DbtrAcct><Id><IBAN>{}</IBAN></Id></DbtrAcct>",
        file.debtor_iban.as_str(),
    );
    // NOTE: EPC132-08 2025 v1.0, 2.54 and 2.61: without a BIC the debtor agent is
    // Other/Identification "NOTPROVIDED".
    xml.push_str("<DbtrAgt><FinInstnId><Othr><Id>NOTPROVIDED</Id></Othr></FinInstnId></DbtrAgt><ChrgBr>SLEV</ChrgBr>");
    for transfer in file.transfers {
        let _ = write!(
            xml,
            "<CdtTrfTxInf><PmtId><EndToEndId>{}</EndToEndId></PmtId>\
             <Amt><InstdAmt Ccy=\"EUR\">{}</InstdAmt></Amt>\
             <Cdtr><Nm>{}</Nm></Cdtr><CdtrAcct><Id><IBAN>{}</IBAN></Id></CdtrAcct>",
            reference(transfer.end_to_end_id)?,
            decimal(transfer.amount.get()),
            name(transfer.creditor_name, 70)?,
            transfer.creditor_iban.as_str(),
        );
        // NOTE: EPC132-08 2025 v1.0, 2.165: one occurrence of Unstructured, at most 140 characters.
        let remittance = latin(transfer.remittance, 140);
        if !remittance.is_empty() {
            let _ = write!(xml, "<RmtInf><Ustrd>{remittance}</Ustrd></RmtInf>");
        }
        xml.push_str("</CdtTrfTxInf>");
    }
    xml.push_str("</PmtInf></CstmrCdtTrfInitn></Document>\n");

    Ok(xml)
}

/// Writes whole cents as a euro amount with two decimals, as `12.05`.
fn decimal(cents: i64) -> String {
    format!("{}.{:02}", cents.div_euclid(100), cents.rem_euclid(100))
}

/// Checks a reference against the rules for identifications.
// NOTE: EPC132-08 2025 v1.0, 1.4: references keep to the Latin character set, never start or end
// with '/' and never hold '//'; a Max35Text holds at most 35.
fn reference(text: &str) -> Result<&str, Pain001Error> {
    let sound = (1..=35).contains(&text.len())
        && text.chars().all(allowed)
        && !text.starts_with('/')
        && !text.ends_with('/')
        && !text.contains("//");
    if sound { Ok(text) } else { Err(Pain001Error::Identifier) }
}

/// Brings a name to the Latin character set within `max` characters.
fn name(text: &str, max: usize) -> Result<String, Pain001Error> {
    let latin = latin(text, max);
    if latin.is_empty() {
        Err(Pain001Error::Name)
    } else {
        Ok(latin)
    }
}

/// Whether `c` is in the Latin character set every SEPA bank supports.
// NOTE: EPC132-08 2025 v1.0, 1.4 Character Set: a to z, A to Z, 0 to 9, "/-?:().,'+" and space.
fn allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || "/-?:().,'+ ".contains(c)
}

/// Writes `text` in the Latin character set: an accented letter as its plain
/// letter, `&` as `+`, any other character as a space; runs of spaces become
/// one, and the result is trimmed and cut to `max` characters. Every
/// character of the result is ASCII and none needs escaping in XML.
fn latin(text: &str, max: usize) -> String {
    let mut out = String::with_capacity(text.len().min(max));
    for c in text.chars() {
        let plain = match c {
            c if allowed(c) => Some(c),
            '&' => Some('+'),
            _ => None,
        };
        match plain.map(String::from).or_else(|| transliterate(c).map(str::to_owned)) {
            Some(letters) => out.push_str(&letters),
            None => out.push(' '),
        }
    }
    let mut collapsed = String::with_capacity(out.len());
    for word in out.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    collapsed.truncate(max);
    collapsed.trim_end().to_owned()
}

/// The plain letters of an accented Latin letter of Latin-1 and Latin
/// Extended-A.
fn transliterate(c: char) -> Option<&'static str> {
    Some(match c {
        'À'..='Å' | 'Ā' | 'Ă' | 'Ą' => "A",
        'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
        'Æ' => "AE",
        'æ' => "ae",
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => "C",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'Ď' | 'Đ' | 'Ð' => "D",
        'ď' | 'đ' | 'ð' => "d",
        'È'..='Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => "E",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => "G",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'Ĥ' | 'Ħ' => "H",
        'ĥ' | 'ħ' => "h",
        'Ì'..='Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => "I",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'Ĳ' => "IJ",
        'ĳ' => "ij",
        'Ĵ' => "J",
        'ĵ' => "j",
        'Ķ' => "K",
        'ķ' | 'ĸ' => "k",
        'Ĺ' | 'Ļ' | 'Ľ' | 'Ŀ' | 'Ł' => "L",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' | 'Ŋ' => "N",
        'ñ' | 'ń' | 'ņ' | 'ň' | 'ŉ' | 'ŋ' => "n",
        'Ò'..='Ö' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' => "O",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'Œ' => "OE",
        'œ' => "oe",
        'Ŕ' | 'Ŗ' | 'Ř' => "R",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'Ś' | 'Ŝ' | 'Ş' | 'Š' => "S",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ſ' => "s",
        'ß' => "ss",
        'Ţ' | 'Ť' | 'Ŧ' => "T",
        'ţ' | 'ť' | 'ŧ' => "t",
        'Þ' => "TH",
        'þ' => "th",
        'Ù'..='Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => "U",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'Ŵ' => "W",
        'ŵ' => "w",
        'Ý' | 'Ŷ' | 'Ÿ' => "Y",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'Ź' | 'Ż' | 'Ž' => "Z",
        'ź' | 'ż' | 'ž' => "z",
        '‘' | '’' | '´' | '`' => "'",
        _ => return None,
    })
}
