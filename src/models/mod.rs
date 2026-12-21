// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

mod aan_de_slag;
mod account;
mod address_list;
mod admin;
pub mod agreement;
pub mod asset;
mod audit_record;
mod bank;
pub mod beginbalans;
mod begroting;
mod betaling_aan_persoon;
mod boekjaar;
mod booking;
mod btw_aangifte;
mod concept;
mod congressus_collection;
mod congressus_invoice;
mod congressus_key;
pub mod congressus_member_sync;
mod congressus_mollie;
mod congressus_proposal;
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
mod kasopname;
mod known_device;
mod kostenplaats;
mod kvk_extract;
mod kvk_number_request;
mod leaving;
mod locale;
mod mcp_access;
mod mcp_grant;
mod mollie_automatic;
mod mollie_connection;
mod mollie_day;
mod mollie_invoice;
mod mollie_reconciliation;
mod mollie_settlement;
mod mollie_transaction;
mod mollie_webhook;
pub mod notice;
mod open_work;
mod passkey;
mod payment_file;
mod ponto_connection;
pub mod ponto_consent;
mod ponto_read;
mod recommand_connection;
mod recommand_fetch;
mod recurring_booking;
mod redaction;
pub mod relatie;
pub mod report;
mod reserve;
pub mod restore_canary;
pub mod retention;
pub mod rgs;
mod role;
mod second_factor;
mod sign_in_domain;
mod signup;
mod subkostenplaats;
mod takeover;
mod user;
mod user_profile;
mod user_session;
mod vereniging;
pub mod vereniging_details;
pub mod vereniging_logo;
pub mod xaf_switch;
mod year_end;

pub use aan_de_slag::{StartItem, StartPolicy, StartStep};
pub use account::{
    Account, AccountChange, AccountId, AccountKind, Bookable, NewAccount, RgsChoice, RgsCode, RgsGroup, RgsMove,
    ShowWhen,
};
pub use address_list::{AddressList, ListError};
pub use admin::{
    Admin, AdminAction, AdminAuditReason, AdminAuditRecord, AdminDocumentStorage, AdminKvkNumberRequest, AdminLogo,
    AdminNotice, AdminQuestion, AdminRole, AdminTakeoverRequest, AdminVereniging, RejectionReason,
};
pub use agreement::{AgreementAcceptance, AgreementError, LegalText};
pub use asset::{
    Asset, AssetDepreciation, AssetError, AssetId, AssetKind, AssetSettings, DepreciationProposal, Disposal,
    GroupMovement, HerzieningRatio, HerzieningRatioId, HerzieningRow, NewAsset, Opening, Pending, ProRata,
    ProposedLine, RatioBasis, RatioError, Ratios, Reconciled, Registered,
};
pub use audit_record::{AuditAction, AuditRecord};
pub use bank::{
    BankAccount, BankAccountId, BankChange, BankError, BankFile, BankFileId, BankLine, BankLineId, BankStatement,
    BankStatements, BankValues, COUNTERPARTY_INDEX, Duplicate, ForeignDetails, ForeignLine, ForeignLineId,
    ForeignProcessing, Imported, KEY_INDEX, LineDetails, MAX_UPLOAD_BYTES, PONTO, Processing, Proposal, Reconciliation,
    Registration, UPLOAD, typed_iban,
};
pub use begroting::{Begroting, BegrotingId, BudgetLine, BudgetWarning, BudgetWarnings, ReserveLine, booked_reserves};
pub use betaling_aan_persoon::{
    AdultChoice, Betaling, BetalingId, BetalingKind, Grond, Jaaroverzicht, Line, NewBetaling, Ontvanger, OntvangerId,
    OntvangerJaar, PersonYear, RegelingJaar, Register, UbdDetails, Warning, YearChoice, ubd_cents,
};
pub use boekjaar::{
    Aangifteperiode, Aangifteschema, AangifteschemaId, Boekjaar, BoekjaarId, BoekjaarPolicy, BoekjaarState, Boekjaren,
    CHOSEN_BOEKJAAR, ClosingReason, ClosingReasonId, Length, Reopening, ReopeningId, today,
};
pub use booking::{Booking, BookingKind, BookingLine, Categories, Draft, DraftLine, LineAsset, Purchase};
pub use btw_aangifte::{BtwAangifte, BtwAangifteId, Tijdvak};
pub use concept::{Concept, ConceptId};
pub use congressus_collection::{
    Collectable, CollectedInvoice, CollectionProposal, CongressusCollection, CongressusCollectionId,
};
pub use congressus_invoice::{CongressusInvoice, CongressusInvoiceId, CongressusSync, RefusedInvoice, SyncOutcome};
pub use congressus_key::CongressusKey;
pub use congressus_member_sync::{CongressusMemberChange, CongressusMemberSync};
pub use congressus_proposal::{
    Blocked, CongressusRevenueAccount, InvoiceBooking, InvoiceProposal, RateAccount, RateProposal, Receivables,
    Skipping, WriteOff, receivables,
};
pub use congressus_webhook::{CongressusWebhook, WebhookError};
pub use declaratie::{
    Approval, Declaratie, DeclaratieBtw, DeclaratieError, DeclaratieId, DeclaratieKind, DeclaratiePolicy,
    DeclaratieStatus, Payee, Rejection, Repayment, SIMPLIFIED_INVOICE_CENTS, Submission, TE_BETALEN_DECLARATIES,
};
pub use document::{
    Current, Decoding, Document, DocumentError, DocumentId, FileKind, INVOICE_INDEX, MAX_KILOBYTES, MAX_READ_TIME,
    MAX_SLOT_WAIT, ReadUpload, Typed, preview::MAX_KEPT_BYTES,
};
pub use fiscal_status::{
    BtwPlicht, BtwStatus, BtwStatusId, FiscalSwitches, NotAnOmzetbelastingnummer, Omzetbelastingnummer,
};
pub use invitation::{
    INVITATION_LIFETIME, Invitation, InvitationError, InvitationId, InvitationPolicy, Invitee, Offer,
};
pub use issuer::{Connection, GOOGLE, Invited, Issuer, IssuerError, IssuerKind, MICROSOFT};
pub use issuer_grant::IssuerGrant;
pub use journal_entry::{Automatic, JournalEntry, JournalEntryId, JournalLine, NewEntry, NewLine, PostingError};
pub use kasopname::{Count, KAS, KASVERSCHILLEN, Kasopname, KasopnameError, KasopnameId};
pub use known_device::{DEVICE_COOKIE, KnownDevice, Notice};
pub use kostenplaats::{Kostenplaatsgroep, KostenplaatsgroepId};
pub use kvk_extract::{KvkExtract, KvkExtractPolicy};
pub use kvk_number_request::{KvkNumberDecision, KvkNumberRefusal, KvkNumberRequest, KvkNumberRequestPolicy};
pub use leaving::{ExitError, LIQUIDATION_DAYS, LeaveDate, LeaveError, LeavePolicy, READ_ONLY_DAYS, TENANT_TABLES};
pub use locale::Locale;
pub use mcp_access::McpAccess;
pub use mcp_grant::{
    Issued, McpConnection, McpGrant, McpGrantId, McpGrantPolicy, McpToken, OAuthAnswer, OAuthError, RandomError,
    Redemption, Refresh, TokenKind, switch_mcp, switched_on,
};
pub use mollie_automatic::MollieAutomatic;
pub use mollie_connection::{
    MollieCongressusProfile, MollieConnection, MollieConnectionError, MollieOpening, MollieOpeningAccount, MollieStart,
};
pub use mollie_day::{
    Coding, MollieCoding, MollieCodingId, MollieDayBooking, MollieDayRow, Origin, ProposedRow, WaitingDay,
};
pub use mollie_invoice::{BankPaid, BankPaidProposal, MollieInvoice, MollieInvoiceId, ProposedInvoice};
pub use mollie_reconciliation::{MollieCheck, MollieReconciliation};
pub use mollie_settlement::{
    MollieSettlement, MollieSettlementBooking, MollieSettlementId, Payouts, ProposedSettlement, SettlementFigures,
    cost_coding,
};
pub use mollie_transaction::{Handling, MollieTransaction, MollieTransactionId, RefusedMovement, recognition_key};
pub use mollie_webhook::MolliePull;
pub use open_work::{OpenItem, OpenWork};
pub use passkey::notice::PasskeyChange;
pub use passkey::{
    CHALLENGE_LIFETIME, Challenge, Check, Passkey, PasskeyError, PasskeyReset, RECOVERY_CODE_LIFETIME, Recovered,
    Recovery, ResetError, backed_up, device_bound,
};
pub use payment_file::{PaymentFile, PaymentFileDeclaratie, PaymentFileError, PaymentFileId, PaymentOrder};
pub use ponto_connection::{PontoAccount, PontoConnection, PontoConnectionError, PontoStart, ReadOutcome};
pub use ponto_consent::PontoConsent;
pub use ponto_read::PontoRead;
pub use recommand_connection::{
    FetchOutcome, RecommandConnection, RecommandConnectionError, client_id as recommand_client_id,
};
pub use recommand_fetch::{ReceivedOutcome, RecommandDocument, RecommandFetch};
pub use recurring_booking::{Interval, MATCH_DAYS, RecurringBooking, RecurringBookingId, Template};
pub use redaction::{NewRedaction, REDACTED, RedactedPart, Redaction, RedactionGround, RedactionId};
pub use relatie::{Open, OpenLine, Relatie, RelatieForm, RelatieId, RelatieKind};
pub use reserve::{
    Bestemming, BestemmingError, BestemmingLine, BestemmingProposal, DecidedBy, EquityRow, Movement, NamedReserve,
    Reserve, ReserveAccount, ReserveDetails, ReserveTransfer, Resultaatbestemming, Target, Transfer, TransferError,
    TransferKind, equity, movements, reserve_accounts,
};
pub use role::{Grant, LedgerPolicy, Role, RoleError, RoleKind, RolePolicy};
pub use second_factor::SecondFactor;
pub use sign_in_domain::{Dns, DomainError, ListedVereniging, SignInDomain, SystemDns};
pub use signup::{
    Application, BoardRole, CODE_ATTEMPTS, CODE_LIFETIME, CodeCheck, DuplicateOn, Signup, SignupCode, SignupContact,
    SignupSignIn, SignupVereniging, VerenigingKind, match_key,
};
pub use subkostenplaats::{Figures, Subkostenplaats, SubkostenplaatsId};
pub use takeover::{NamingExtract, OBJECTION_DAYS, TakeoverError, TakeoverPolicy, TakeoverRequest};
pub use user::{
    Admission, CONGRESSUS_MEMBER_INDEX, ISSUER_CONFIRMATION, Leaving, ONE_FACTOR, Person, SESSION_LIFETIME,
    SignInAccess, SignInAccount, User, UserId, Users, usable,
};
pub use user_profile::{EMAIL_CONFIRMATION_LIFETIME, ProfileError};
pub use user_session::UserSession;
pub use vereniging::{
    IntegrationPolicy, Kostenplaats, KostenplaatsId, MailKind, NoticeRecipient, ReadOnly, Vereniging, VerenigingId,
    VerenigingStatus,
};
pub use vereniging_details::VerenigingPolicy;
pub use vereniging_logo::{LogoDecision, LogoError, LogoPolicy, VerenigingLogo};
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
            serde::Serialize, serde::Deserialize, laravel::prelude::Newtype, rmcp::schemars::JsonSchema,
        )]
        #[schemars(crate = "rmcp::schemars")]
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
