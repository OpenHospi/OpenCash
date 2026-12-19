// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

mod aan_de_slag;
mod account;
mod admin;
pub mod agreement;
pub mod asset;
mod audit_record;
mod bank;
pub mod beginbalans;
mod begroting;
mod bestuurswissel;
mod betaling_aan_persoon;
mod boekjaar;
mod booking;
mod btw_aangifte;
mod concept;
mod congressus_collection;
mod congressus_invoice;
mod congressus_key;
mod congressus_proposal;
mod congressus_role;
mod congressus_role_watch;
mod congressus_webhook;
pub mod decision;
mod declaratie;
mod document;
pub mod dormancy;
mod fiscal_status;
mod invitation;
mod issuer;
mod issuer_grant;
mod journal_entry;
mod known_device;
mod kostenplaats;
mod kvk_extract;
mod leaving;
mod locale;
mod mollie_automatic;
mod mollie_connection;
mod mollie_day;
mod mollie_invoice;
mod mollie_reconciliation;
mod mollie_settlement;
mod mollie_transaction;
mod mollie_webhook;
pub mod notice;
mod passkey;
mod payment_file;
mod ponto_connection;
mod ponto_read;
mod recurring_booking;
mod redaction;
pub mod report;
mod reserve;
pub mod retention;
pub mod rgs;
mod role;
mod second_factor;
mod sign_in_domain;
mod signup;
mod subkostenplaats;
mod takeover;
mod user;
mod vereniging;
pub mod xaf_switch;
mod year_end;

pub use aan_de_slag::{StartItem, StartPolicy, StartStep};
pub use account::{Account, AccountChange, AccountId, AccountKind, Bookable, NewAccount, RgsChoice, RgsMove, ShowWhen};
pub use admin::{
    Admin, AdminAction, AdminAuditReason, AdminAuditRecord, AdminNotice, AdminQuestion, AdminRole,
    AdminTakeoverRequest, AdminVereniging, RejectionReason,
};
pub use agreement::{AgreementAcceptance, AgreementError, LegalText};
pub use asset::{
    Asset, AssetDepreciation, AssetError, AssetId, AssetKind, AssetSettings, DepreciationProposal, Disposal,
    GroupMovement, HerzieningRatio, HerzieningRatioId, HerzieningRow, NewAsset, Opening, Pending, ProRata,
    ProposedLine, RatioBasis, RatioError, Ratios, Reconciled, Registered,
};
pub use audit_record::{AuditAction, AuditRecord};
pub use bank::{
    BankAccount, BankAccountId, BankError, BankFile, BankFileId, BankLine, BankLineId, BankStatement, BankStatements,
    Duplicate, Imported, LineDetails, MAX_UPLOAD_BYTES, PONTO, Processing, Proposal, Registration, UPLOAD, typed_iban,
};
pub use begroting::{Begroting, BegrotingId, BudgetLine, BudgetWarning, BudgetWarnings, ReserveLine, booked_reserves};
pub use bestuurswissel::Bestuurswissel;
pub use betaling_aan_persoon::{
    AdultChoice, Betaling, BetalingId, BetalingKind, Grond, Jaaroverzicht, Line, NewBetaling, Ontvanger, OntvangerId,
    OntvangerJaar, PersonYear, RegelingJaar, Register, UbdDetails, Warning, YearChoice, ubd_cents,
};
pub use boekjaar::{
    Aangifteperiode, Aangifteschema, AangifteschemaId, Boekjaar, BoekjaarId, BoekjaarPolicy, BoekjaarState, Boekjaren,
    Length, Reopened, ReopenedMail, ReopenedNotice, Reopening, ReopeningId, today,
};
pub use booking::{Booking, BookingKind, BookingLine, Categories, Draft, DraftLine};
pub use btw_aangifte::{BtwAangifte, BtwAangifteId, Tijdvak};
pub use concept::{Concept, ConceptId};
pub use congressus_collection::{
    Collectable, CollectedInvoice, CollectionProposal, CongressusCollection, CongressusCollectionId,
};
pub use congressus_invoice::{
    CongressusInvoice, CongressusInvoiceId, CongressusSync, Ran, RefusedInvoice, SyncOutcome,
};
pub use congressus_key::CongressusKey;
pub use congressus_proposal::{
    Blocked, CongressusRevenueAccount, InvoiceBooking, InvoiceProposal, RateAccount, RateProposal, Receivables,
    Skipping, WriteOff, receivables,
};
pub use congressus_role::{
    CongressusRoleMapping, CongressusRoleProposal, MappedRole, MappedSource, ProposalError, ProposalOutcome,
    ProposedRole,
};
pub use congressus_role_watch::{CongressusRoleWatch, EndedMail};
pub use congressus_webhook::{CongressusWebhook, WebhookError};
pub use declaratie::{
    Approval, Declaratie, DeclaratieError, DeclaratieId, DeclaratieKind, DeclaratieMail, DeclaratieNotice,
    DeclaratiePolicy, DeclaratieStatus, Payee, Rejection, Repayment, SIMPLIFIED_INVOICE_CENTS, Submission,
    TE_BETALEN_DECLARATIES,
};
pub use document::{
    Current, Decoding, Document, DocumentError, DocumentId, MAX_KILOBYTES, MAX_READ_TIME, MAX_SLOT_WAIT, ReadUpload,
    Typed,
};
pub use fiscal_status::{
    BtwPlicht, BtwStatus, BtwStatusId, FiscalSwitches, NotAnOmzetbelastingnummer, Omzetbelastingnummer,
};
pub use invitation::{
    FromCongressus, Invitation, InvitationError, InvitationId, InvitationMail, InvitationPolicy, Invitee, Offer,
    SendInvitation,
};
pub use issuer::{Connection, Invited, Issuer, IssuerError, IssuerKind};
pub use issuer_grant::IssuerGrant;
pub use journal_entry::{Automatic, JournalEntry, JournalEntryId, JournalLine, NewEntry, NewLine, PostingError};
pub use known_device::{DEVICE_COOKIE, KnownDevice, Notice, UnknownDeviceMail, UnknownDeviceNotice};
pub use kostenplaats::{Kostenplaatsgroep, KostenplaatsgroepId};
pub use kvk_extract::{KvkExtract, KvkExtractPolicy, TeamKvkExtractMail, TeamKvkExtractNotice};
pub use leaving::{
    DeletionConfirmedMail, ExitError, LIQUIDATION_DAYS, LeaveDate, LeaveError, LeavePolicy, LeavingMail, LeavingNotice,
    READ_ONLY_DAYS, TENANT_TABLES,
};
pub use locale::Locale;
pub use mollie_automatic::MollieAutomatic;
pub use mollie_connection::{
    MollieCongressusProfile, MollieConnection, MollieConnectionError, MollieOpening, MollieOpeningAccount, MollieStart,
};
pub use mollie_day::{
    Coding, MollieCoding, MollieCodingId, MollieDayBooking, MollieDayRow, Origin, ProposedRow, WaitingDay,
};
pub use mollie_invoice::{BankPaid, BankPaidProposal, MollieInvoice, MollieInvoiceId, ProposedInvoice};
pub use mollie_reconciliation::{ClosingReason, ClosingReasonId, MollieCheck, MollieReconciliation};
pub use mollie_settlement::{
    MollieSettlement, MollieSettlementBooking, MollieSettlementId, Payouts, ProposedSettlement, SettlementFigures,
    cost_coding,
};
pub use mollie_transaction::{Handling, MollieTransaction, MollieTransactionId, RefusedMovement, recognition_key};
pub use mollie_webhook::MolliePull;
pub use passkey::notice::{PasskeyChange, PasskeyChangedMail, PasskeyNotice};
pub use passkey::{
    Check, HardwareKeyMail, HardwareKeyNotice, Passkey, PasskeyError, PasskeyReset, Recovered, Recovery,
    RecoveryCodeMail, ResetError, backed_up, device_bound,
};
pub use payment_file::{PaymentFile, PaymentFileDeclaratie, PaymentFileError, PaymentFileId, PaymentOrder};
pub use ponto_connection::{PontoAccount, PontoConnection, PontoConnectionError, PontoStart};
pub use ponto_read::PontoRead;
pub use recurring_booking::{Interval, MATCH_DAYS, RecurringBooking, RecurringBookingId, Template};
pub use redaction::{NewRedaction, REDACTED, RedactedPart, Redaction, RedactionGround, RedactionId};
pub use reserve::{
    Bestemming, BestemmingError, BestemmingLine, BestemmingProposal, DecidedBy, EquityRow, Movement, NamedReserve,
    Reserve, ReserveAccount, ReserveDetails, ReserveTransfer, Resultaatbestemming, Target, Transfer, TransferError,
    TransferKind, equity, movements, reserve_accounts,
};
pub use role::{Grant, LedgerPolicy, Role, RoleError, RoleKind, RolePolicy};
pub use second_factor::{FailedSecondFactorMail, FailedSecondFactorNotice, SecondFactor};
pub use sign_in_domain::{Dns, DomainError, SignInDomain, SystemDns};
pub use signup::{
    Application, BoardRole, CODE_ATTEMPTS, CodeCheck, Signup, SignupCode, SignupCodeMail, SignupSignIn,
    SignupVereniging, TeamSignupMail, TeamSignupNotice, VerenigingKind,
};
pub use subkostenplaats::{Figures, Subkostenplaats, SubkostenplaatsId};
pub use takeover::{
    NamingExtract, OBJECTION_DAYS, TakeoverError, TakeoverMailing, TakeoverObjectedMail, TakeoverPolicy,
    TakeoverRequest, TakeoverRequestedMail, TeamTakeoverMail, TeamTakeoverNotice,
};
pub use user::{ONE_FACTOR, Person, SESSION_LIFETIME, User, UserId, Users};
pub use vereniging::{
    IntegrationPolicy, Kostenplaats, KostenplaatsId, MailKind, NoticeRecipient, Vereniging, VerenigingId,
    VerenigingStatus,
};
pub use xaf_switch::{
    XafAccount, XafAccountId, XafCode, XafCodeId, XafFile, XafFileId, XafLine, XafLineId, XafSwitch, XafSwitchId,
};
pub use year_end::{
    CheckItem, Checklist, ChecklistItem, Extension, ExtensionError, JaarstukkenExtension, JaarstukkenTerm, YearEndCheck,
};

/// Defines the id of a model, so one id never passes for another.
macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, Hash,
            serde::Serialize, serde::Deserialize, laravel::prelude::Newtype,
        )]
        pub struct $name(i64);

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }

        impl std::str::FromStr for $name {
            type Err = std::num::ParseIntError;

            fn from_str(id: &str) -> Result<Self, Self::Err> {
                id.parse().map(Self)
            }
        }

        impl From<i64> for $name {
            fn from(id: i64) -> Self {
                Self(id)
            }
        }

        impl From<$name> for i64 {
            fn from(id: $name) -> Self {
                id.0
            }
        }
    };
}
use id;
