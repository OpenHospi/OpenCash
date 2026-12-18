// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The SEPA payment file (pain.001) the penningmeester makes of approved declaraties, to upload at
//! the bank (docs/ARCHITECTURE.md 4.5 "Uitbetalen").

use laravel::auth::Authorizable;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_bank::{CreditTransfer, CreditTransfers, Iban, Pain001Error, write_pain001};
use opencash_money::Amount;
use serde::{Deserialize, Serialize};

use crate::models::{
    AuditAction, AuditRecord, BankAccount, BankAccountId, Declaratie, DeclaratieId, DeclaratieStatus, LedgerPolicy,
    User, UserId, Vereniging, VerenigingId, today,
};

super::id! {
    /// Identifies a payment file.
    PaymentFileId
}

/// How the vereniging pays its approved declaraties.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeclaratiePayout {
    /// The penningmeester pays each one at the bank.
    #[default]
    Hand,
    /// OpenCash writes a pain.001 file to upload at the bank.
    Sepa,
}

/// Why no payment file is made or written.
#[derive(Debug, thiserror::Error, Status)]
pub enum PaymentFileError {
    #[error("the payment file holds no declaratie that waits for payment")]
    #[status(404)]
    Empty,
    #[error("the payment file cannot be written: {0}")]
    #[status(422)]
    Unwritable(#[from] Pain001Error),
}

/// A pain.001 file of declaraties, paid from one bank account of the vereniging. Its XML is written
/// again from its declaraties on every download.
#[model(table = "payment_files")]
pub struct PaymentFile {
    pub id: PaymentFileId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub bank_account_id: BankAccountId,
    pub made_by: UserId,
    #[default]
    pub made_at: Timestamp,
    /// The day the bank executes the transfers.
    pub execution_on: Date,
}

/// A declaratie in a payment file, until the penningmeester releases it.
#[model(table = "payment_file_declaraties")]
pub struct PaymentFileDeclaratie {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub payment_file_id: PaymentFileId,
    pub declaratie_id: DeclaratieId,
    pub released_by: Option<UserId>,
    pub released_at: Option<Timestamp>,
}

/// The approved declaraties the penningmeester pays in one file, and the account they are paid from.
#[laravel::input]
#[validate(authenticated)]
pub struct PaymentOrder {
    #[validate(required.message("required"))]
    pub bank: BankAccountId,
    #[validate(
        required.message("required"),
        max_items(500).message("paymentFileMany")
    )]
    pub declaraties: Vec<DeclaratieId>,
}

impl PaymentFile {
    /// Makes a payment file of approved declaraties that are in no other file, paid from `bank`,
    /// executed today.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `declaraties`
    /// while the vereniging pays by hand, or for a declaratie that is not
    /// approved or in another file, and on `bank` for a bank account of another vereniging.
    // NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen": with the setting on a pain.001 file, OpenCash makes
    // the file of approved declaraties; a declaratie is in one file until it is released.
    pub async fn make(actor: &User, source: &str, order: PaymentOrder) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        if Vereniging::find_or_fail(vereniging).await?.declaratie_payout != DeclaratiePayout::Sepa {
            invalid!(declaraties => "paymentFileByHand");
        }
        let bank = BankAccount::query()
            .filter(BankAccount::vereniging_id.eq(vereniging) & BankAccount::id.eq(order.bank))
            .first()
            .await?;
        let Some(bank) = bank else {
            invalid!(bank => "paymentFileBank");
        };
        let mut chosen = order.declaraties;
        chosen.sort_unstable_by_key(|id| i64::from(*id));
        chosen.dedup();
        let payable = Declaratie::query()
            .filter(
                Declaratie::vereniging_id.eq(vereniging)
                    & Declaratie::id.is_in(&chosen)
                    & Declaratie::status.eq(DeclaratieStatus::Goedgekeurd),
            )
            .lock_for_update()
            .count()
            .await?;
        let in_a_file = PaymentFileDeclaratie::query()
            .filter(
                PaymentFileDeclaratie::vereniging_id.eq(vereniging)
                    & PaymentFileDeclaratie::declaratie_id.is_in(&chosen)
                    & PaymentFileDeclaratie::released_at.is_null(),
            )
            .exists()
            .await?;
        if payable != chosen.len() as u64 || in_a_file {
            invalid!(declaraties => "paymentFileDeclaratie");
        }

        let file = create!(Self {
            vereniging_id: vereniging,
            bank_account_id: bank.id,
            made_by: actor.id,
            execution_on: today()?,
        })
        .await?;
        for declaratie in chosen {
            create!(PaymentFileDeclaratie {
                vereniging_id: vereniging,
                payment_file_id: file.id,
                declaratie_id: declaratie,
            })
            .await?;
        }
        AuditRecord::write(
            Some(actor.id),
            AuditAction::PaymentFileMade,
            file.id.into(),
            Some(source),
        )
        .await?;

        Ok(file)
    }

    /// Writes the pain.001 file of `id` with every declaratie it still holds that waits for
    /// payment, and records the download. Returns the file name and the XML.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a `404` for a file of another
    /// vereniging or one without a declaratie left to pay, a [`PaymentFileError::Unwritable`] for
    /// one the writer refuses, and a [`crate::encryption::KeyError`].
    // NOTE: EPC132-08 SCT C2PSP IG 2025 v1.0 and Betaalvereniging NL IG SCT 2023 v1.0: one
    // pain.001.001.09 message, each declaratie one transfer to the IBAN and holder its submitter gave.
    pub async fn download(actor: &User, source: &str, id: PaymentFileId) -> laravel::Result<(String, String)> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let file = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::id.eq(id))
            .first_or_fail()
            .await?;
        let held: Vec<DeclaratieId> = PaymentFileDeclaratie::query()
            .filter(
                PaymentFileDeclaratie::vereniging_id.eq(vereniging)
                    & PaymentFileDeclaratie::payment_file_id.eq(id)
                    & PaymentFileDeclaratie::released_at.is_null(),
            )
            .get()
            .await?
            .into_iter()
            .map(|line| line.declaratie_id)
            .collect();
        let declaraties = Declaratie::query()
            .filter(
                Declaratie::vereniging_id.eq(vereniging)
                    & Declaratie::id.is_in(&held)
                    & Declaratie::status.eq(DeclaratieStatus::Goedgekeurd),
            )
            .order_by(Declaratie::id)
            .get()
            .await?;
        if declaraties.is_empty() {
            return Err(PaymentFileError::Empty.into());
        }

        let bank = BankAccount::query()
            .filter(BankAccount::vereniging_id.eq(vereniging) & BankAccount::id.eq(file.bank_account_id))
            .first_or_fail()
            .await?;
        let debtor = Iban::parse(&bank.decrypt_iban().await?).ok().or_abort(500)?;
        let mut payees = Vec::with_capacity(declaraties.len());
        for declaratie in &declaraties {
            let payee = declaratie.payee().await?.or_abort(500)?;
            let iban = Iban::parse(&payee.iban).ok().or_abort(500)?;
            let remittance = format!(
                "Declaratie {}: {}",
                declaratie.id,
                declaratie.decrypt_description().await?
            );
            payees.push((
                format!("OPENCASH-D{}", declaratie.id),
                Amount::new(declaratie.cents).ok().or_abort(500)?,
                payee.holder,
                iban,
                remittance,
            ));
        }
        let transfers: Vec<CreditTransfer<'_>> = payees
            .iter()
            .map(|(end_to_end_id, amount, holder, iban, remittance)| CreditTransfer {
                end_to_end_id,
                amount: *amount,
                creditor_name: holder,
                creditor_iban: iban,
                remittance,
            })
            .collect();
        let message_id = format!("OPENCASH-{vereniging}-{id}");
        let name = Vereniging::find_or_fail(vereniging).await?.name;
        let xml = write_pain001(&CreditTransfers {
            message_id: &message_id,
            created_at: laravel::now().in_tz("Europe/Amsterdam")?.datetime(),
            execution_date: file.execution_on,
            debtor_name: &name,
            debtor_iban: &debtor,
            transfers: &transfers,
        })
        .map_err(PaymentFileError::from)?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::PaymentFileDownloaded,
            id.into(),
            Some(source),
        )
        .await?;

        Ok((format!("{message_id}.xml"), xml))
    }

    /// Releases a declaratie from the file that holds it, so a later file may pay it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a `404` for a declaratie of
    /// another vereniging, one in no file, or one that was paid.
    pub async fn release(actor: &User, source: &str, declaratie: DeclaratieId) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let waiting = Declaratie::query()
            .filter(
                Declaratie::vereniging_id.eq(vereniging)
                    & Declaratie::id.eq(declaratie)
                    & Declaratie::status.eq(DeclaratieStatus::Goedgekeurd),
            )
            .lock_for_update()
            .exists()
            .await?;
        if !waiting {
            return Err(PaymentFileError::Empty.into());
        }
        let mut line = PaymentFileDeclaratie::query()
            .filter(
                PaymentFileDeclaratie::vereniging_id.eq(vereniging)
                    & PaymentFileDeclaratie::declaratie_id.eq(declaratie)
                    & PaymentFileDeclaratie::released_at.is_null(),
            )
            .first()
            .await?
            .ok_or(PaymentFileError::Empty)?;
        update!(line {
            released_by: Some(actor.id),
            released_at: Some(laravel::now().timestamp())
        })
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::PaymentFileReleased,
            declaratie.into(),
            Some(source),
        )
        .await
    }

    /// Returns, per approved declaratie of `vereniging` in a file, the file that holds it.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn holding(vereniging: VerenigingId) -> laravel::Result<Vec<PaymentFileDeclaratie>> {
        PaymentFileDeclaratie::query()
            .filter(PaymentFileDeclaratie::vereniging_id.eq(vereniging) & PaymentFileDeclaratie::released_at.is_null())
            .get()
            .await
    }
}

impl Vereniging {
    /// Sets how the vereniging of `actor` pays its approved declaraties.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the database's error.
    // NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen": the penningmeester chooses in the settings.
    pub async fn set_payout(actor: &User, payout: DeclaratiePayout) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let mut vereniging = Self::find_or_fail(actor.vereniging_id).await?;
        update!(vereniging {
            declaratie_payout: payout
        })
        .await?;

        AuditRecord::write(
            Some(actor.id),
            AuditAction::DeclaratiePayoutSet,
            vereniging.id.into(),
            None,
        )
        .await
    }
}
