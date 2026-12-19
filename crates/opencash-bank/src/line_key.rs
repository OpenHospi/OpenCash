// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The key a statement line is stored under, so the same line read twice is
//! refused the second time.

use std::fmt::Write as _;

use jiff::civil::Date;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{AccountNumber, BankAmount, BankTransactionCode, CreditDebit, Payment};

/// The key of a statement line on its account.
///
/// The bank's own reference wins, then the entry reference; a line with
/// neither gets a derived key. Both references are optional in the
/// Betaalvereniging guideline ([0..1], items 2.77 and 2.84). Every key
/// carries the line's ordinal among the lines with the same reference or
/// content on the same account and booking date in the file, counted from 1:
/// the ABN AMRO sample file gives one `AcctSvcrRef` to several entries.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LineKey {
    /// The bank's reference, `AcctSvcrRef`.
    AccountServicer {
        /// The reference.
        reference: String,
        /// The ordinal among lines with this reference.
        ordinal: u32,
    },
    /// The entry reference, `NtryRef`.
    Entry {
        /// The reference.
        reference: String,
        /// The ordinal among lines with this reference.
        ordinal: u32,
    },
    /// The id Ponto Connect gives a transaction, a UUID unique per account; a line read through
    /// Ponto carries no file, so it has no ordinal but 1.
    Ponto {
        /// The transaction id, lowercase.
        id: String,
    },
    /// The SHA-256 of the line's content.
    Derived {
        /// The digest of the content.
        digest: [u8; 32],
        /// The ordinal among lines with this content.
        ordinal: u32,
    },
}

/// The version of the derived key [`LineContent`] hashes now. Version 1 left
/// out each payment's additional text (`AddtlTxInf`), so two lines that
/// differ only there took their ordinal from their order in the file.
pub const LINE_KEY_VERSION: i16 = 2;

/// The version that left out each payment's additional text.
pub(crate) const FIRST_LINE_KEY_VERSION: i16 = 1;

/// Why a stored line key does not parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the stored line key is malformed")]
pub struct MalformedLineKey;

/// The content a derived key hashes: never a statement or message id, which
/// de Volksbank renumbers on every download.
pub(crate) struct LineContent<'a> {
    pub account: &'a AccountNumber,
    pub booking_date: Date,
    pub value_date: Option<Date>,
    pub amount: BankAmount,
    pub reversal: bool,
    pub code: &'a BankTransactionCode,
    pub payments: &'a [Payment],
    pub additional_info: Option<&'a str>,
}

impl LineContent<'_> {
    /// Returns the SHA-256 over every field of key `version`, each
    /// length-prefixed so no two different lines hash the same bytes.
    pub(crate) fn digest(&self, version: i16) -> [u8; 32] {
        let mut hash = Sha256::new();
        let mut field = |value: Option<&str>| match value {
            Some(text) => {
                hash.update(u32::try_from(text.len()).unwrap_or(u32::MAX).to_be_bytes());
                hash.update(text.as_bytes());
            }
            None => hash.update(u32::MAX.to_be_bytes()),
        };
        match self.account {
            AccountNumber::Iban(iban) => field(Some(iban.as_str())),
            AccountNumber::Other { id, .. } => field(Some(id)),
        }
        field(Some(&self.booking_date.to_string()));
        field(self.value_date.map(|date| date.to_string()).as_deref());
        field(Some(&self.amount.amount.get().to_string()));
        field(Some(match self.amount.direction {
            CreditDebit::Credit => "CRDT",
            CreditDebit::Debit => "DBIT",
        }));
        if let Some(domain) = &self.code.domain {
            field(Some(&domain.domain));
            field(Some(&domain.family));
            field(Some(&domain.sub_family));
        } else {
            field(None);
        }
        if let Some(proprietary) = &self.code.proprietary {
            field(Some(&proprietary.code));
            field(proprietary.issuer.as_deref());
        } else {
            field(None);
        }
        for payment in self.payments {
            let counterparty = payment.counterparty(self.amount.direction, self.reversal);
            let iban = counterparty.and_then(|party| match &party.account {
                Some(AccountNumber::Iban(iban)) => Some(iban.as_str()),
                _ => None,
            });
            field(iban);
            field(payment.references.end_to_end_id.as_deref());
            for line in &payment.remittance.unstructured {
                field(Some(line));
            }
            for reference in &payment.remittance.structured {
                field(Some(&reference.reference));
            }
            if version > FIRST_LINE_KEY_VERSION {
                field(payment.additional_info.as_deref());
            }
        }
        // NOTE: no specification governs this: our own design. The entry's
        // additional text counts as remittance text, for lines without details.
        field(self.additional_info);
        hash.finalize().into()
    }
}

impl LineKey {
    /// Returns the key as text, for a unique index next to the account.
    pub fn to_stored(&self) -> String {
        match self {
            Self::AccountServicer { reference, ordinal } => format!("svcr:{ordinal}:{reference}"),
            Self::Entry { reference, ordinal } => format!("ntry:{ordinal}:{reference}"),
            Self::Ponto { id } => format!("ponto:1:{id}"),
            Self::Derived { digest, ordinal } => {
                let mut stored = format!("drv:{ordinal}:");
                for byte in digest {
                    // Writing to a String cannot fail.
                    let _ = write!(stored, "{byte:02x}");
                }
                stored
            }
        }
    }

    /// Parses a key from its stored text.
    ///
    /// # Errors
    ///
    /// Returns [`MalformedLineKey`] for text [`LineKey::to_stored`] does not
    /// write.
    pub fn from_stored(stored: &str) -> Result<Self, MalformedLineKey> {
        let (kind, rest) = stored.split_once(':').ok_or(MalformedLineKey)?;
        let (ordinal, value) = rest.split_once(':').ok_or(MalformedLineKey)?;
        let ordinal = match ordinal.parse::<u32>() {
            Ok(number) if number >= 1 && number.to_string() == ordinal => number,
            _ => return Err(MalformedLineKey),
        };
        let reference = || {
            (1..=35)
                .contains(&value.chars().count())
                .then(|| value.to_owned())
                .ok_or(MalformedLineKey)
        };
        match kind {
            "svcr" => Ok(Self::AccountServicer {
                reference: reference()?,
                ordinal,
            }),
            "ntry" => Ok(Self::Entry {
                reference: reference()?,
                ordinal,
            }),
            "ponto" if ordinal == 1 && is_uuid(value) => Ok(Self::Ponto { id: value.to_owned() }),
            "drv" => {
                if value.len() != 64 || !value.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                    return Err(MalformedLineKey);
                }
                let mut digest = [0_u8; 32];
                for (byte, pair) in digest.iter_mut().zip(value.as_bytes().chunks(2)) {
                    let pair = std::str::from_utf8(pair).map_err(|_| MalformedLineKey)?;
                    *byte = u8::from_str_radix(pair, 16).map_err(|_| MalformedLineKey)?;
                }
                Ok(Self::Derived { digest, ordinal })
            }
            _ => Err(MalformedLineKey),
        }
    }
}

/// Says whether `text` is a UUID in its lowercase hyphenated form.
fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
        })
}

impl LineKey {
    /// Returns the key of a transaction Ponto Connect gives with id `id`, or `None` for an id that
    /// is no UUID.
    pub fn ponto(id: &str) -> Option<Self> {
        let id = id.to_ascii_lowercase();
        is_uuid(&id).then_some(Self::Ponto { id })
    }
}
