// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db;
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{BoardRole, DuplicateOn, SignupSignIn, VerenigingId, VerenigingKind, VerenigingStatus};
use crate::kvk::KvkCheck;
use crate::kvk::extract::Outcome;

/// What a person of the OpenCash team may do on the admin dashboard, from the Workspace group
/// they are in at sign-in (`docs/ARCHITECTURE.md` 4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AdminRole {
    /// Reads the review queue and the metadata of each vereniging, and decides on a signup.
    Support,
    /// Reads what support reads, and takes the decisions of the stichting's bestuur: suspending a
    /// vereniging, lifting its suspension, recording a preservation order and deciding a bezwaar.
    Bestuur,
    /// The scheduled exit deletion; never a person who signs in.
    Schedule,
}

impl AdminRole {
    /// Tells whether this role takes the decisions of the stichting's bestuur.
    #[must_use]
    pub const fn decides(self) -> bool {
        matches!(self, Self::Bestuur)
    }
}

/// A person of the OpenCash team signed in to the admin dashboard, as the session holds them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Admin {
    /// The Google account's `sub`, which never changes and names the person in the audit log.
    pub sub: String,
    pub email: String,
    pub role: AdminRole,
    /// When the person signed in.
    pub at: Timestamp,
    /// When the session last served a request.
    pub seen: Timestamp,
}

impl Admin {
    /// What the dashboard shows the admin of themselves: the address and the role.
    #[must_use]
    pub fn shown(&self) -> serde_json::Value {
        serde_json::json!({ "email": self.email, "role": self.role })
    }
}

/// What an admin did. The database refuses a decision of the bestuur by another role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AdminAction {
    SignedIn,
    SignedOut,
    /// The admin opened the metadata of a vereniging.
    VerenigingViewed,
    /// The bestuur suspended a vereniging, with a reason; the database sets its status in the same
    /// transaction.
    VerenigingSuspended,
    /// The bestuur lifted a suspension, with a reason; the database returns the vereniging to the
    /// status it had before the suspension in the same transaction.
    SuspensionLifted,
    /// The bestuur recorded that an order to preserve the vereniging's data runs; the retention
    /// schedule deletes nothing of it until the hold is lifted (`docs/ARCHITECTURE.md` 4.14).
    HoldStarted,
    /// The bestuur recorded that the order to preserve the vereniging's data ended.
    HoldLifted,
    /// The bestuur sent a notice to one vereniging, or to every vereniging when the record names
    /// none; the app sends it (verwerkersovereenkomst artikel 10, 12, 13, 18 and 19).
    NoticeSent,
    /// The scheduled exit deletion destroyed the key of a vereniging that left; its rows follow in
    /// the same run (`docs/ARCHITECTURE.md` 4.11).
    KeyDeleted,
    /// The bestuur approved the open takeover request of a vereniging after its 14 days to object;
    /// the database marks it in the same transaction and the app sends the invitation.
    TakeoverApproved,
    /// The bestuur refused the open takeover request of a vereniging; the database marks it and
    /// clears the applicant in the same transaction.
    TakeoverRefused,
    /// The team approved a pending vereniging; the database makes it active.
    VerenigingApproved,
    /// The team asked a pending vereniging a question, which the penningmeester answers in the app.
    QuestionAsked,
    /// The team rejected a pending vereniging with a fixed reason and an optional note; the
    /// database makes it read-only for the 30 days before its deletion.
    VerenigingRejected,
    /// The bestuur recorded the day a bezwaar against a rejection came in; nothing of the
    /// vereniging is deleted while it runs (verwerkersovereenkomst artikel 15 lid 6).
    ObjectionReceived,
    /// The bestuur upheld the bezwaar; the database makes the vereniging active.
    ObjectionUpheld,
    /// The bestuur dismissed the bezwaar; the database counts the 30 days before the deletion from
    /// that day.
    ObjectionDismissed,
    /// The team approved the logo the record names; the sign-in list shows it from then on.
    LogoApproved,
    /// The team rejected the logo the record names, with a reason; the bestuur hears it by mail.
    LogoRejected,
    /// The team opened the signup of new verenigingen; the database opens it in the same
    /// transaction.
    SignupsOpened,
    /// The team closed the signup of new verenigingen; the database closes it in the same
    /// transaction.
    SignupsClosed,
    /// The team approved the open request of a vereniging for its KvK number; the database sets the
    /// number in the same transaction.
    KvkNumberApproved,
    /// The team rejected the open request of a vereniging for its KvK number, with a reason the
    /// bestuur hears by mail.
    KvkNumberRejected,
}

/// The fixed reason of a rejected signup (`docs/ARCHITECTURE.md` 4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RejectionReason {
    /// Another legal form, or a VvE.
    NotAVereniging,
    NotInTheNetherlands,
    WrongDetails,
    /// No answer to the team's question within 14 days.
    NoAnswer,
    Abuse,
}

impl RejectionReason {
    /// Returns the value the database stores and the strings name.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotAVereniging => "not_a_vereniging",
            Self::NotInTheNetherlands => "not_in_the_netherlands",
            Self::WrongDetails => "wrong_details",
            Self::NoAnswer => "no_answer",
            Self::Abuse => "abuse",
        }
    }
}

/// One link in the admin audit chain. The database numbers and hashes it on insert and refuses to
/// change or remove it.
#[model(table = "admin_audit_records")]
pub struct AdminAuditRecord {
    pub id: i64,
    #[default]
    pub at: Timestamp,
    /// The admin's Google `sub`, an id rather than a name, so the chain holds no personal data.
    pub actor: String,
    pub role: AdminRole,
    pub action: AdminAction,
    pub vereniging_id: Option<VerenigingId>,
    /// The day a bezwaar came in, on its [`AdminAction::ObjectionReceived`] only.
    pub received_on: Option<Date>,
    /// The logo a decision on a logo is about, on those decisions only.
    pub logo_id: Option<i64>,
}

impl AdminAuditRecord {
    /// Records that `admin` did `action`, on the admin connection.
    ///
    /// # Errors
    ///
    /// Returns the database's error, such as its refusal of a decision by the support role.
    pub async fn record(admin: &Admin, action: AdminAction, vereniging: Option<VerenigingId>) -> laravel::Result<Self> {
        create!(Self {
            actor: &admin.sub,
            role: admin.role,
            action,
            vereniging_id: vereniging
        })
        .await
    }

    /// Records a decision on `vereniging` with its reason, and for a rejection its note, in one
    /// transaction. The database refuses a suspension, a lift, a question or a rejection without a
    /// reason, and a reason on any other action.
    ///
    /// # Errors
    ///
    /// Returns the database's error, such as its refusal to suspend a rejected vereniging.
    pub async fn decide(
        admin: &Admin,
        action: AdminAction,
        vereniging: VerenigingId,
        reason: &str,
        note: Option<&str>,
    ) -> laravel::Result<Self> {
        db::transaction(async |_| {
            let record = Self::record(admin, action, Some(vereniging)).await?;
            create!(AdminAuditReason {
                record_id: record.id,
                reason,
                note
            })
            .await?;
            Ok(record)
        })
        .await
    }
}

impl AdminAuditRecord {
    /// Records that `admin` received a bezwaar against the rejection of `vereniging` on `received_on`.
    ///
    /// # Errors
    ///
    /// Returns the database's error, such as its refusal by the support role, for a vereniging that
    /// is not rejected, while a bezwaar runs, or for a day before the rejection or after today.
    pub async fn receive_objection(
        admin: &Admin,
        vereniging: VerenigingId,
        received_on: Date,
    ) -> laravel::Result<Self> {
        create!(Self {
            actor: &admin.sub,
            role: admin.role,
            action: AdminAction::ObjectionReceived,
            vereniging_id: vereniging,
            received_on
        })
        .await
    }

    /// Records that `admin` sends a notice with `subject` and `body` to `vereniging`, or to every
    /// vereniging, in one transaction. The app sends it within a minute; the database refuses a
    /// notice by the support role.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn send_notice(
        admin: &Admin,
        vereniging: Option<VerenigingId>,
        subject: &str,
        body: &str,
    ) -> laravel::Result<Self> {
        db::transaction(async |_| {
            let record = Self::record(admin, AdminAction::NoticeSent, vereniging).await?;
            create!(AdminNotice {
                record_id: record.id,
                subject,
                body
            })
            .await?;
            Ok(record)
        })
        .await
    }
}

/// A notice of the stichting's bestuur: its subject and text beside its record in the admin audit
/// chain. The app reads it to send it; the admin writes it and never sees an address.
#[model(table = "admin_notices")]
pub struct AdminNotice {
    pub id: i64,
    pub record_id: i64,
    pub subject: String,
    pub body: String,
}

/// Why the bestuur took a decision. It lies beside its record, outside the hash chain, because free
/// text may name a person: deleting it leaves the chain whole (AVG art. 17).
#[model(table = "admin_audit_reasons")]
pub struct AdminAuditReason {
    pub id: i64,
    pub record_id: i64,
    pub reason: String,
    pub note: Option<String>,
}

/// A question of the review with the penningmeester's answer, as the admin view shows it.
#[model(table = "admin_questions")]
pub struct AdminQuestion {
    #[key]
    pub record_id: i64,
    pub vereniging_id: VerenigingId,
    pub created_at: Timestamp,
    pub question: String,
    pub answer: Option<String>,
    pub answered_at: Option<Timestamp>,
}

/// The metadata of a vereniging the admin dashboard reads: who it is, where it stands with the
/// OpenCash team, and usage counters. It holds no ledger data, document or key.
#[model(table = "admin_verenigingen")]
pub struct AdminVereniging {
    pub id: VerenigingId,
    pub name: String,
    pub status: VerenigingStatus,
    pub users: i64,
    pub journal_entries: i64,
    pub documents: i64,
    /// Whether it set an end date, its vereffening ended or it was rejected: only then may its
    /// deletion start.
    pub leaving: bool,
    /// The signup's metadata, for a vereniging that signed up (`docs/ARCHITECTURE.md` 4.3).
    pub submitted_at: Option<Timestamp>,
    pub kvk_number: Option<String>,
    pub kvk_check: Option<KvkCheck>,
    pub city: Option<String>,
    pub sign_in: Option<SignupSignIn>,
    pub email_domain: Option<String>,
    pub board_role: Option<BoardRole>,
    pub about: Option<String>,
    pub link: Option<String>,
    /// Whether the signup goes to the front of the review queue.
    pub fast_lane: Option<bool>,
    pub kind: Option<VerenigingKind>,
    pub btw_plichtig: Option<bool>,
    /// Whether an order to preserve its data runs, so its retention schedule deletes nothing.
    pub held: bool,
    /// What the check of its uploaded KvK extract found, if one was uploaded.
    pub kvk_extract: Option<Outcome>,
    /// The day the bezwaar against its rejection came in, while that bezwaar runs.
    pub objection_received_on: Option<Date>,
    /// The administration its signup may double, by name, and what they share (#1264).
    pub duplicate_of: Option<VerenigingId>,
    pub duplicate_name: Option<String>,
    pub duplicate_on: Option<DuplicateOn>,
    /// The applicant's contact, sealed; [`super::SignupContact::open`] opens it for the page.
    #[serde(skip)]
    pub contact: Option<String>,
}

impl AdminVereniging {
    /// Counts the signups waiting for review, which the dashboard's sidebar shows on every page.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn pending_count() -> laravel::Result<u64> {
        Self::query()
            .filter(Self::status.eq(VerenigingStatus::Pending))
            .count()
            .await
    }
}

/// A takeover request as the admin dashboard reads it: when, the claimed place in the bestuur, the
/// seal of the extract and where it stands, without the applicant's name or address.
#[model(table = "admin_takeover_requests")]
pub struct AdminTakeoverRequest {
    pub id: i64,
    pub vereniging_id: VerenigingId,
    pub board_role: BoardRole,
    pub extract_signed_at: Timestamp,
    pub requested_at: Timestamp,
    /// The end of the 14 days to object; the database refuses an approval before it.
    pub objections_end: Timestamp,
    pub objected_at: Option<Timestamp>,
    pub approved_at: Option<Timestamp>,
    pub refused_at: Option<Timestamp>,
    pub invited_at: Option<Timestamp>,
}

impl AdminTakeoverRequest {
    /// Returns the last takeover request of `vereniging`.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn last(vereniging: VerenigingId) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging))
            .order_by(Self::id.desc())
            .first()
            .await
    }
}

/// A logo that waits for the team's decision, as the admin view shows it: the vereniging's name and
/// the image, nothing else of the vereniging.
#[model(table = "admin_logos")]
pub struct AdminLogo {
    pub id: i64,
    pub vereniging_id: VerenigingId,
    pub name: String,
    pub uploaded_at: Timestamp,
    pub image: Vec<u8>,
}

impl AdminAuditRecord {
    /// Records `admin`'s decision on `logo`, with the reason of a rejection in the same
    /// transaction. The database marks the logo, and on a rejection writes the notice the bestuur
    /// is mailed.
    ///
    /// # Errors
    ///
    /// Returns the database's error, such as its refusal of a logo that was decided or replaced.
    pub async fn decide_logo(admin: &Admin, logo: &AdminLogo, reason: Option<&str>) -> laravel::Result<Self> {
        let action = if reason.is_some() {
            AdminAction::LogoRejected
        } else {
            AdminAction::LogoApproved
        };
        db::transaction(async |_| {
            let record = create!(Self {
                actor: &admin.sub,
                role: admin.role,
                action,
                vereniging_id: logo.vereniging_id,
                logo_id: logo.id
            })
            .await?;
            if let Some(reason) = reason {
                create!(AdminAuditReason {
                    record_id: record.id,
                    reason
                })
                .await?;
            }
            Ok(record)
        })
        .await
    }
}

/// A vereniging's request for its KvK number that waits for the team, as the admin view shows it:
/// the vereniging's name, the number and what free.bedrijfsdata.nl listed for it.
#[model(table = "admin_kvk_number_requests")]
pub struct AdminKvkNumberRequest {
    pub id: i64,
    pub vereniging_id: VerenigingId,
    pub name: String,
    pub kvk_number: String,
    pub kvk_check: KvkCheck,
    pub registered_name: Option<String>,
    pub registered_city: Option<String>,
    pub requested_at: Timestamp,
    /// Whether a passing signed KvK extract of the number moves the request up the queue.
    pub fast_lane: bool,
    /// What the check of the vereniging's uploaded KvK extract found, if one was uploaded.
    pub kvk_extract: Option<Outcome>,
    /// Whether another administration holds the number by now, so only a rejection is left.
    pub in_use: bool,
}

impl AdminKvkNumberRequest {
    /// Lists the requests that wait, the fast lane first, then the oldest.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn queue() -> laravel::Result<Vec<Self>> {
        let mut requests = Self::query().get().await?;
        // NOTE: docs/ARCHITECTURE.md 4.3: a passing signed extract moves a request up, as at signup.
        requests.sort_by_key(|request| (!request.fast_lane, request.requested_at));
        Ok(requests)
    }
}

impl AdminAuditRecord {
    /// Records `admin`'s decision on `request`, with the reason of a rejection in the same
    /// transaction. The database marks the request, on an approval sets the vereniging's KvK number,
    /// and writes the notice the bestuur is mailed.
    ///
    /// # Errors
    ///
    /// Returns the database's error, such as its refusal of a request that was decided or of a
    /// number another administration holds by now.
    pub async fn decide_kvk_number(
        admin: &Admin,
        request: &AdminKvkNumberRequest,
        reason: Option<&str>,
    ) -> laravel::Result<Self> {
        let action = if reason.is_some() {
            AdminAction::KvkNumberRejected
        } else {
            AdminAction::KvkNumberApproved
        };
        db::transaction(async |_| {
            let record = Self::record(admin, action, Some(request.vereniging_id)).await?;
            if let Some(reason) = reason {
                create!(AdminAuditReason {
                    record_id: record.id,
                    reason
                })
                .await?;
            }
            Ok(record)
        })
        .await
    }
}

/// How much storage one vereniging's documents take in one boekjaar, as the admin dashboard reads
/// it: a count and the encrypted size, never a name, a content or an amount.
#[derive(Debug, db::FromRow)]
pub struct AdminDocumentStorage {
    pub vereniging_id: VerenigingId,
    pub name: String,
    /// The boekjaar the documents count in, or `None` for documents uploaded outside every boekjaar.
    pub boekjaar_id: Option<i64>,
    pub starts_on: Option<Date>,
    pub ends_on: Option<Date>,
    pub documents: i64,
    /// The bytes the files and preview pages take, encrypted, as the disk and the backups hold them.
    pub stored_bytes: i64,
}

impl AdminDocumentStorage {
    /// How many times the median a vereniging's boekjaar takes before the dashboard marks it.
    // NOTE: docs/ARCHITECTURE.md 4.1 (#1165): a mark is a reason to look, never an action.
    pub const OUTLIER_TIMES_MEDIAN: i64 = 5;

    /// Lists the storage of every vereniging per boekjaar, the largest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn all() -> laravel::Result<Vec<Self>> {
        db::query!(
            "SELECT vereniging_id, name, boekjaar_id, starts_on, ends_on, documents, stored_bytes
               FROM admin_document_storage ORDER BY stored_bytes DESC, vereniging_id, starts_on"
        )
        .select_as::<Self>()
        .await
    }

    /// The median of the stored sizes, the lower middle one for an even count; `None` without rows.
    #[must_use]
    pub fn median(rows: &[Self]) -> Option<i64> {
        let mut sizes: Vec<i64> = rows.iter().map(|row| row.stored_bytes).collect();
        sizes.sort_unstable();
        sizes.get(sizes.len().checked_sub(1)? / 2).copied()
    }
}
