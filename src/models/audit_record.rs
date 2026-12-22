// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::model::{create, model};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{McpGrantId, UserId, VerenigingId};

/// What changed. The subject of each action is named with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    /// A role was given; the subject is the role.
    RoleGranted,
    /// A role was changed into another; the subject is the new role, which names the old one.
    RoleChanged,
    /// A role was revoked; the subject is the ended role.
    RoleRevoked,
    /// A bestuurslid was proposed as penningmeester; the subject is the role.
    PenningmeesterProposed,
    /// A second bestuurslid confirmed the proposal; the subject is the role.
    PenningmeesterConfirmed,
    /// A bestuurslid may book; the subject is the role.
    BookingAllowed,
    /// A bestuurslid may no longer book; the subject is the role.
    BookingWithdrawn,
    /// The penningmeester closed a boekjaar; the subject is the boekjaar.
    BoekjaarClosed,
    /// The retention schedule deleted a boekjaar whose retention ended; the subject is the boekjaar.
    BoekjaarDeleted,
    /// The retention schedule deleted an entry a deleted boekjaar kept for a document still
    /// current; the subject is the entry.
    KeptEntryDeleted,
    /// The retention schedule deleted the closed file read in before the first boekjaar; the
    /// subject is the file.
    XafFileDeleted,
    /// The penningmeester opened a closed boekjaar again; the subject is the boekjaar.
    BoekjaarReopened,
    /// The ALV adopted the jaarstukken of a boekjaar; the subject is the boekjaar.
    BoekjaarVastgesteld,
    /// The penningmeester ticked a point of the year-end checklist; the subject is the boekjaar.
    YearEndCheckTicked,
    /// The penningmeester took the tick off a point of the year-end checklist; the subject is the
    /// boekjaar.
    YearEndCheckUnticked,
    /// The penningmeester set the months the statuten give for the jaarstukken; the subject is the
    /// vereniging.
    JaarstukkenTermSet,
    /// The penningmeester recorded that the ALV extended the term of the jaarstukken; the subject
    /// is the boekjaar.
    JaarstukkenTermExtended,
    /// The penningmeester wrote the grondslagen of the toelichting, or went back to OpenCash's
    /// sentence; the subject is the vereniging.
    GrondslagenSet,
    /// The penningmeester recorded or changed the purpose and decision of a reserve; the subject
    /// is its account.
    ReserveSet,
    /// The penningmeester released a reserve or redesignated it; the subject is the transfer.
    ReserveTransferred,
    /// The penningmeester booked the resultaatbestemming of a boekjaar; the subject is its row.
    ResultaatbestemmingBooked,
    /// The penningmeester set a row of the btw aangifteschema; the subject is the vereniging.
    AangifteschemaChanged,
    /// The penningmeester set a row of the btw status; the subject is the vereniging.
    BtwStatusChanged,
    /// The penningmeester entered, changed or removed the btw-id; the subject is the vereniging.
    BtwIdChanged,
    /// The penningmeester entered, changed or removed the omzetbelastingnummer; the subject is the
    /// vereniging.
    OmzetbelastingnummerChanged,
    /// The penningmeester marked a btw tijdvak as aangegeven; the subject is the vereniging.
    BtwTijdvakAangegeven,
    /// The penningmeester took the mark off a btw tijdvak; the subject is the vereniging.
    BtwTijdvakHeropend,
    /// The penningmeester set the vpb, voorraad and boekverkoop switches; the subject is the
    /// vereniging.
    FiscalSwitchesChanged,
    /// An account was added to the chart; the subject is the account.
    AccountAdded,
    /// An account was renamed, renumbered, moved, linked, enabled or disabled; the subject is the
    /// account.
    AccountChanged,
    /// Every account number got longer; the subject is the vereniging.
    AccountNumbersLengthened,
    /// The penningmeester confirmed the move to a later RGS release, which applies when the next
    /// boekjaar opens; the subject is the vereniging.
    RgsMoveConfirmed,
    /// A kostenplaats was added; the subject is the kostenplaats.
    KostenplaatsAdded,
    /// A kostenplaats was renamed, renumbered, switched on or off, or marked as a commissie or not;
    /// the subject is the kostenplaats.
    KostenplaatsChanged,
    /// An unused kostenplaats was removed; the subject is the kostenplaats.
    KostenplaatsRemoved,
    /// The penningmeester named the groups of kostenplaatsen; the subject is the vereniging.
    KostenplaatsgroepenNamed,
    /// A subkostenplaats was added; the subject is the subkostenplaats.
    SubkostenplaatsAdded,
    /// A subkostenplaats was renamed, renumbered, or switched on or off; the subject is the
    /// subkostenplaats.
    SubkostenplaatsChanged,
    /// An unused subkostenplaats was removed; the subject is the subkostenplaats.
    SubkostenplaatsRemoved,
    /// The penningmeester turned the subkostenplaatsen on or off; the subject is the vereniging.
    SubkostenplaatsenSwitched,
    /// A version of the begroting of a boekjaar was started; the subject is the version.
    BegrotingAdded,
    /// The begrote amounts of a voorlopig version were set; the subject is the version.
    BegrotingChanged,
    /// The ALV adopted a version of the begroting; the subject is the version.
    BegrotingAdopted,
    /// The penningmeester set the share of the begrote lasten at which OpenCash warns; the subject
    /// is the vereniging.
    BudgetWarningSet,
    /// The penningmeester set or cleared the floor of the algemene reserve; the subject is the
    /// vereniging.
    BufferFloorSet,
    /// The penningmeester set the days after the expense within which a declaratie is on time; the
    /// subject is the vereniging.
    DeclaratieDeadlineSet,
    /// A journal entry was posted; the subject is the entry.
    JournalEntryPosted,
    /// A journal entry was posted that reverses another; the subject is the new entry.
    JournalEntryReversed,
    /// A journal entry was posted that corrects another, after the reversal of the original; the
    /// subject is the new entry.
    JournalEntryCorrected,
    /// An invitation e-mail was sent; the subject is the invitation.
    InvitationSent,
    /// A document was uploaded; the subject is the document.
    DocumentUploaded,
    /// A document was linked to a posted entry; the subject is the document.
    DocumentLinked,
    /// The uploader typed the amount, date or counterparty of a document still to link; the
    /// subject is the document.
    DocumentDescribed,
    /// The penningmeester set until when a document is current; the subject is the document.
    DocumentCurrentSet,
    /// The penningmeester registered a bank account; the subject is the bank account.
    BankAccountRegistered,
    /// A bank statement was imported; the subject is the statement.
    BankStatementImported,
    /// An accepted statement upload was kept as it came; the subject is the kept file.
    BankFileKept,
    /// A bank line was booked from Te verwerken; the subject is the line.
    BankLineProcessed,
    /// A read through Ponto stored a line in another currency than the euro; the subject is the line.
    BankForeignLineRead,
    /// A line in another currency was booked from Te verwerken; the subject is the line.
    BankForeignLineProcessed,
    /// A stored bank line read again moved from its line key of version 1 to version 2; the subject
    /// is the line.
    BankLineKeyUpgraded,
    /// The penningmeester confirmed a possible duplicate as a duplicate; the subject is the line.
    BankLineDuplicateConfirmed,
    /// The penningmeester kept a possible duplicate as a line of its own; the subject is the line.
    BankLineDuplicateKept,
    /// A waiting line read through Ponto took the values the bank corrected; the subject is the line.
    BankLineCorrectedByBank,
    /// A read through Ponto noted what the bank changed in a booked line; the subject is the line.
    BankLineChangedByBank,
    /// The penningmeester saw what the bank changed in a booked line; the subject is the line.
    BankLineBankChangesSeen,
    /// A member submitted a declaratie; the subject is the declaratie.
    DeclaratieSubmitted,
    /// The penningmeester approved and booked a declaratie; the subject is the declaratie.
    DeclaratieApproved,
    /// The penningmeester rejected a declaratie; the subject is the declaratie.
    DeclaratieRejected,
    /// A bank line repaid an approved declaratie; the subject is the declaratie.
    DeclaratiePaid,
    /// A rejected declaratie lost its receipt and IBAN at the end of their retention; the subject
    /// is the declaratie.
    DeclaratieCleared,
    /// The penningmeester set how the vereniging paid its declaraties; the subject is the
    /// vereniging.
    DeclaratiePayoutSet,
    /// The penningmeester made a payment file; the subject is the file.
    PaymentFileMade,
    /// A role holder downloaded a payment file; the subject is the file.
    PaymentFileDownloaded,
    /// The penningmeester released a declaratie from its payment file; the subject is the
    /// declaratie.
    PaymentFileReleased,
    /// A bestuurslid took the full export of a boekjaar; the subject is the boekjaar.
    BoekjaarExported,
    /// A bestuurslid set the last day before the vereniging leaves OpenCash; the subject is the
    /// vereniging.
    LeaveDateSet,
    /// A bestuurslid changed the name or the general e-mail address; the subject is the vereniging.
    VerenigingDetailsChanged,
    /// A bestuurslid asked the OpenCash team for the vereniging's KvK number; the subject is the
    /// request.
    KvkNumberRequested,
    /// A bestuurslid withdrew the end date; the subject is the vereniging.
    LeaveDateWithdrawn,
    /// The OpenCash team recorded the end of the vereffening; the subject is the vereniging.
    LiquidationEnded,
    /// A bestuurslid accepted a text for the vereniging in the signup; the subject is the
    /// acceptance.
    AgreementAccepted,
    /// A user added a passkey; the subject is the passkey.
    PasskeyAdded,
    /// A user removed a passkey; the subject is the passkey.
    PasskeyRemoved,
    /// A user got new recovery codes; the subject is the user.
    RecoveryCodesIssued,
    /// A user changed their own name; the subject is the user.
    NameChanged,
    /// A user asked to change their e-mail address and was sent the confirmation link; the subject
    /// is the user.
    EmailChangeAsked,
    /// A user confirmed a new e-mail address with the link; the subject is the user.
    EmailChanged,
    /// A user made a new passkey with a recovery code and an e-mailed code; the subject is the user.
    RecoveryCodeUsed,
    /// A bestuurslid proposed to reset the passkeys of a penningmeester; the subject is the reset.
    PasskeyResetProposed,
    /// The bestuurslid who proposed to reset the passkeys of a penningmeester withdrew it; the
    /// subject is the reset.
    PasskeyResetWithdrawn,
    /// A proposal to reset the passkeys of a penningmeester expired unconfirmed, recorded when a
    /// new proposal took its place; the subject is the reset.
    PasskeyResetExpired,
    /// Every passkey of a user was revoked by someone else, who sent a new invitation; the subject
    /// is the reset.
    PasskeysReset,
    /// An account went to a new person: its name changed, its passkeys, recovery codes, sessions
    /// and issuer link went, and a new invitation left; the subject is the reset.
    AccountHandedOver,
    /// A user signed in; the subject is the user.
    SignedIn,
    /// A user signed in through the vereniging's issuer with one factor (its `amr` proved no more);
    /// the subject is the user.
    SignedInWithOneFactor,
    /// A user signed in through the vereniging's issuer with an `amr` of `mfa`, `hwk` or `swk`; the
    /// subject is the user.
    SignedInWithMoreFactors,
    /// A user who signed in through the issuer with one factor added a passkey as the second
    /// factor; the subject is the user.
    SecondFactorPassed,
    /// A passkey given as the second factor after a sign-in through the issuer was refused; the
    /// subject is the user.
    SecondFactorFailed,
    /// A first sign-in through the vereniging's issuer made an account without a role; the subject
    /// is the user. Kept for the records it wrote: no sign-in makes an account since #709.
    IssuerAccountCreated,
    /// A sign-in through the vereniging's issuer linked the issuer's account to a user, from an
    /// invitation link or from Mijn account; the subject is the user.
    IssuerAccountLinked,
    /// The penningmeester connected or changed the vereniging's issuer; the subject is the issuer.
    IssuerConnected,
    /// The penningmeester removed the vereniging's issuer; the subject is the issuer.
    IssuerDisconnected,
    /// The penningmeester switched on the IBAN prefill from the issuer; the subject is the issuer.
    IbanPrefillOn,
    /// The penningmeester switched off the IBAN prefill, which removed the kept IBANs; the subject is
    /// the issuer.
    IbanPrefillOff,
    /// The vereniging's issuer refused a signed-in user's grant, or could not vouch for a user with
    /// an MCP grant for a whole session time, which ended every session of the user; the subject is
    /// the user.
    IssuerRevoked,
    /// A sign-in domain was proved by its DNS TXT record; the subject is the domain.
    SignInDomainVerified,
    /// A sign-in domain was removed; the subject is the domain.
    SignInDomainRemoved,
    /// Every session of a user ended, by the user or by a change to their role; the subject is the
    /// user.
    SessionsEnded,
    /// The vereniging's Transit key got a new version, which rewrapped its data key; the subject is
    /// the vereniging.
    TransitKeyRotated,
    /// A new data key became current and the old one began to retire; the subject is the
    /// vereniging.
    DataKeyReplacementStarted,
    /// A batch of encrypted fields or blind indexes moved to the current data key; the subject is
    /// the vereniging.
    FieldsReencrypted,
    /// The description and reason of a posted entry moved to the current data key, their plaintext
    /// unchanged; the subject is the entry. Kept for the records it wrote: a replacement records
    /// each batch as [`AuditAction::FieldsReencrypted`] since #1455.
    EntryReencrypted,
    /// The name of a linked document moved to the current data key, its plaintext unchanged; the
    /// subject is the document. Kept for the records it wrote, as [`AuditAction::EntryReencrypted`].
    DocumentReencrypted,
    /// The penningmeester read in the XAF files of a switch to OpenCash, which wait for the mapping;
    /// the subject is the switch.
    XafImportRead,
    /// The penningmeester dropped a switch before confirming it; the subject is the switch.
    XafImportDiscarded,
    /// The penningmeester confirmed the mapping of a switch, which posted the beginbalans and kept
    /// the history; the subject is the switch.
    XafImportConfirmed,
    /// Every field was under the new data key and the old one was dropped; the subject is the
    /// vereniging.
    DataKeyReplaced,
    /// The penningmeester switched the requirement of a passkey that cannot be backed up on or off;
    /// the subject is the vereniging.
    HardwareKeyRequirementSwitched,
    /// A passkey that can be backed up was refused, or did not count, for a role that needs one that
    /// cannot; the subject is the user.
    SyncedPasskeyRefused,
    AssetMade,
    AssetRemoved,
    AssetDisposed,
    AssetsDepreciated,
    AssetSettingsSet,
    /// The penningmeester set a deduction ratio of a boekjaar for the herziening; the subject is the
    /// ratio.
    HerzieningRatioSet,
    /// A payment to a person went into the register; the subject is the payment.
    BetalingRecorded,
    /// A payment recorded in error left the register; the subject is the payment.
    BetalingRemoved,
    /// What the register holds about a person changed: the age in a year, or the address and date
    /// of birth; the subject is the person.
    OntvangerChanged,
    /// The vereniging recorded its ground for the vrijwilligersregeling or whether it is
    /// inhoudingsplichtig in a calendar year; the subject is the year.
    RegelingJaarSet,
    /// The penningmeester connected the vereniging's Mollie account, or connected it again; the
    /// subject is the connection.
    MollieConnected,
    /// The Mollie connection ended and its token was revoked: by the penningmeester, or because the
    /// vereniging left; the subject is the connection.
    MollieDisconnected,
    /// The scheduled pull stored new movements of the vereniging's Mollie balance; the subject is
    /// the connection.
    MolliePulled,
    /// The penningmeester linked the vereniging's bank accounts through Ponto Connect, or linked
    /// them again; the subject is the connection.
    PontoConnected,
    /// The Ponto integration ended at Ponto and its token was forgotten: by the penningmeester, or
    /// because the vereniging left or fell dormant; the subject is the connection.
    PontoDisconnected,
    /// OpenCash read the accounts and their new booked lines through Ponto Connect; the subject is
    /// the connection.
    PontoRead,
    /// The penningmeester moved the first day OpenCash reads an account through Ponto; the subject
    /// is the Ponto account.
    PontoStartChanged,
    /// The penningmeester linked the vereniging's Recommand team for Peppol, or linked it again;
    /// the subject is the connection.
    RecommandConnected,
    /// The Recommand link ended and its grant was revoked: by the penningmeester, or because the
    /// vereniging left; the subject is the connection.
    RecommandDisconnected,
    /// OpenCash fetched the vereniging's Peppol inbox at Recommand; the subject is the connection.
    RecommandFetched,
    /// The penningmeester saved the vereniging's Congressus API key, or replaced it; the subject is
    /// the key's row.
    CongressusKeySaved,
    /// The penningmeester removed the Congressus API key; the subject is the key's row.
    CongressusKeyRemoved,
    /// A bestuurslid uploaded the KvK extract and OpenCash checked it; the subject is the
    /// extract's row, which keeps what the check found.
    KvkExtractChecked,
    /// The penningmeester chose the day the Mollie pull starts and the Mollie-saldo account; the
    /// subject is the connection.
    MollieStartChosen,
    /// The penningmeester marked the Mollie website profile Congressus takes its payments through,
    /// or cleared it; the subject is the connection.
    MollieCongressusProfileChosen,
    /// The penningmeester posted the entry that brings the Mollie-saldo account to Mollie's
    /// balance at the start; the subject is the connection.
    MollieOpeningPosted,
    /// The penningmeester booked a Congressus sale invoice from its proposal; the subject is the
    /// invoice.
    CongressusInvoiceBooked,
    /// The penningmeester wrote off what an uncollectible Congressus invoice had open; the subject
    /// is the invoice.
    CongressusInvoiceWrittenOff,
    /// The penningmeester skipped a Congressus invoice without an entry; the subject is the invoice.
    CongressusInvoiceSkipped,
    /// The penningmeester booked a bank line as the direct debit or storno of a Congressus invoice;
    /// the subject is the invoice.
    CongressusInvoiceCollected,
    /// The penningmeester remembered a revenue account for an invoice type and btw percentage; the
    /// subject is the account.
    CongressusRevenueAccountRemembered,
    /// Mollie's balance at the start agreed with the books, so no opening entry is due; the
    /// subject is the connection.
    MollieOpeningAgreed,
    /// The penningmeester closed a boekjaar while the Mollie-saldo account did not agree with
    /// Mollie, or Mollie could not be reached, and gave a reason; the subject is the reason.
    MollieDifferenceAccepted,
    /// The penningmeester closed a boekjaar with year-end points unticked and gave a reason; the
    /// subject is the reason.
    YearEndPointsAccepted,
    /// The penningmeester confirmed a day's proposal of Mollie payments; the subject is the entry.
    MollieDayBooked,
    /// The penningmeester kept the coding of a Mollie recognition key with Onthouden; the subject
    /// is the coding.
    MollieCodingRemembered,
    /// The penningmeester booked the costs Mollie withheld from a settlement; the subject is the
    /// settlement.
    MollieSettlementBooked,
    /// The penningmeester deducted the btw of a Mollie invoice; the subject is the invoice.
    MollieInvoiceBooked,
    /// The penningmeester marked a Mollie movement OpenCash does not book as handled; the subject
    /// is the movement.
    MollieMovementHandled,
    /// The penningmeester turned booking Mollie's proposals without a click on or off; the subject
    /// is the connection.
    MollieAutomaticChanged,
    /// The penningmeester made a recurring booking; the subject is the recurring booking.
    RecurringBookingCreated,
    /// The penningmeester skipped the due booking of a recurring booking without posting it.
    RecurringBookingSkipped,
    /// The penningmeester stopped a recurring booking.
    RecurringBookingStopped,
    /// A relatie was added; the subject is the relatie.
    RelatieAdded,
    /// A relatie was renamed, given another kind or IBAN, or marked inactive; the subject is the
    /// relatie.
    RelatieChanged,
    /// The name, IBAN and member id of a relatie were erased; the subject is the relatie.
    RelatieForgotten,
    /// The penningmeester took a personal-data item out of a posted entry or its document; the
    /// subject is the redaction.
    PersonalDataRedacted,
    /// Someone without access asked to take the administration over; the subject is the request.
    TakeoverRequested,
    /// A role holder objected to a takeover request, which stopped it; the subject is the request.
    TakeoverObjected,
    /// The app invited the applicant of an approved takeover request as penningmeester; the
    /// subject is the request.
    TakeoverInvited,
    /// A bestuurslid uploaded the vereniging's logo; the subject is the logo.
    LogoUploaded,
    /// The Congressus member sync, or the issuer's sign-in at a proven domain whose switch is on,
    /// made a user without a role; the subject is the user.
    MemberAdmitted,
    /// The Congressus member sync found a member outside the chosen statuses; the subject is the
    /// user.
    MemberLeft,
    /// The penningmeester changed which members the Congressus member sync reads or whether they
    /// sign in; the subject is the Congressus key.
    MemberAccessChanged,
    /// The penningmeester switched whether everyone the issuer vouches for at a proven domain signs
    /// in; the subject is the domain.
    DomainAccessChanged,
    /// A user let an MCP client act for them; the subject is the grant.
    McpGrantApproved,
    /// An authorization code was presented again, which ended its grant; the subject is the grant.
    McpCodeReplayed,
    /// A refresh token was presented after it was exchanged, which ended its grant; the subject is
    /// the grant.
    McpRefreshTokenReplayed,
    /// The client revoked its refresh token, which ended the grant; the subject is the grant.
    McpGrantRevoked,
    /// The client revoked an access token; the subject is the token.
    McpAccessTokenRevoked,
    /// The penningmeester switched the MCP-koppeling on; the subject is the vereniging.
    McpSwitchedOn,
    /// The penningmeester switched the MCP-koppeling off, which ended every grant; the subject is
    /// the vereniging.
    McpSwitchedOff,
}

/// One link in a vereniging's audit chain. The database numbers and hashes it on insert and
/// refuses to change or remove it.
#[model]
pub struct AuditRecord {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    /// Who acted: `None` for the operator at the console, or for a proposal that expired.
    pub actor_id: Option<UserId>,
    pub action: AuditAction,
    pub subject_id: i64,
    /// The request id, the job id or the console command the change came from.
    pub source: Option<String>,
    /// The MCP grant of the client the change came through.
    pub mcp_grant_id: Option<McpGrantId>,
}

impl AuditRecord {
    /// Records a change in the current vereniging, in the transaction that makes the change, with
    /// the request, job or command it came from.
    ///
    /// # Errors
    ///
    /// Returns the database's error, which rolls the change back with the record.
    pub async fn write(
        actor: Option<UserId>,
        action: AuditAction,
        subject_id: i64,
        source: Option<&str>,
    ) -> laravel::Result<()> {
        create!(AuditRecord {
            actor_id: actor,
            action,
            subject_id,
            source: source.map(str::to_owned),
            mcp_grant_id: laravel::context::get_hidden::<McpGrantId>(crate::mcp::GRANT),
        })
        .await
        .map(drop)
    }
}
