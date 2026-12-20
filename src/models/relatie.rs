// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The relaties of a vereniging: the members, suppliers and sponsors its debiteuren and
//! crediteuren name, so the open items add up per relatie.

use std::collections::HashMap;

use laravel::auth::Authorizable;
use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_bank::Iban;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};

use crate::congressus::members::Member;
use crate::encryption;
use crate::models::declaratie::TE_BETALEN_DECLARATIES;
use crate::models::report::RECEIVABLE;
use crate::models::{
    AccountId, AuditAction, AuditRecord, BankLine, BoekjaarId, JournalEntryId, Leaving, LedgerPolicy, REDACTED, User, UserId,
    VerenigingId, XafLineId, typed_iban,
};

super::id! {
    /// Identifies a relatie of a vereniging.
    RelatieId
}

/// The source of the audit records the Congressus member sync writes.
const MEMBER_SYNC: &str = "congressus.member_sync";

/// The RGS code of the crediteuren.
// NOTE: RGS 3.9: BSchCre holds the crediteuren (schulden aan leveranciers en handelskredieten).
pub(crate) const CREDITEUREN: &str = "BSchCre";

/// The RGS codes of the accounts whose lines name a relatie: the debiteuren, the receivables from
/// leden, the crediteuren and the declaraties still to pay to leden.
// NOTE: #973 (owner, 2026-12-19): the open items of an ALV are these accounts per relatie; a
// declaratie, a Congressus invoice and a bank or Mollie match book on no other.
pub const OPEN_ITEMS: [&str; 4] = [RECEIVABLE[0], RECEIVABLE[1], CREDITEUREN, TE_BETALEN_DECLARATIES];

/// Whether a line on an account with `rgs_code` may name a relatie.
pub fn holds_open_items(rgs_code: &str) -> bool {
    OPEN_ITEMS.iter().any(|code| rgs_code.starts_with(code))
}

/// What a relatie is to the vereniging. Only a label: no kind changes what a relatie may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub enum RelatieKind {
    Lid,
    Leverancier,
    Sponsor,
    Overig,
}

/// A member, supplier or sponsor of a vereniging.
#[model(table = "relaties")]
pub struct Relatie {
    pub id: RelatieId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub kind: RelatieKind,
    /// Encrypted as record `relaties/<id>/name`.
    pub name: Vec<u8>,
    /// Encrypted as record `relaties/<id>/iban`.
    pub iban: Option<Vec<u8>>,
    /// The blind index of `iban`, under the field of a bank line's counterparty IBAN.
    pub iban_index: Option<Vec<u8>>,
    /// The Congressus member id, encrypted as record `relaties/<id>/congressus_member`.
    pub congressus_member: Option<Vec<u8>>,
    /// The blind index of `congressus_member`, under the field of a user's member id.
    pub congressus_member_index: Option<Vec<u8>>,
    /// The member's account in OpenCash, if they have one.
    pub user_id: Option<UserId>,
    /// A member who left Congressus.
    pub inactive: bool,
    /// The member's number at the association, encrypted as record `relaties/<id>/member_number`.
    #[default]
    pub member_number: Option<Vec<u8>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A relatie's name, kind and IBAN, as the penningmeester types them.
#[derive(Debug, Clone)]
pub struct RelatieForm<'a> {
    pub name: &'a str,
    pub kind: RelatieKind,
    pub iban: Option<&'a Iban>,
}

/// The open items of one relatie at a date, or of the lines without one when `relatie` is `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Open {
    /// Cents the relatie owes the vereniging: the debit saldo of the debiteuren and the receivables
    /// from leden.
    pub receivable: i64,
    /// Cents the vereniging owes the relatie: the credit saldo of the crediteuren and the
    /// declaraties still to pay.
    pub payable: i64,
}

impl Open {
    /// Whether nothing is open.
    pub fn settled(self) -> bool {
        self.receivable == 0 && self.payable == 0
    }
}

/// A line of a relatie's history.
#[derive(Debug, Serialize)]
pub struct HistoryLine {
    /// `None` for a line of the boekjaar before the switch date, which the XAF holds.
    pub entry: Option<JournalEntryId>,
    pub number: Option<i64>,
    pub boekjaar: BoekjaarId,
    pub booked_on: Date,
    pub description: String,
    pub account: AccountId,
    /// Cents, debit positive and credit negative.
    pub cents: i64,
    /// The ids of the documents of its entry, the first uploaded first.
    pub documents: Vec<i64>,
}

#[derive(db::FromRow)]
struct OpenRow {
    relatie_id: Option<RelatieId>,
    receivable: i64,
    payable: i64,
}

#[derive(db::FromRow)]
struct HistoryRow {
    entry: Option<JournalEntryId>,
    xaf_line: Option<XafLineId>,
    number: Option<i64>,
    boekjaar: BoekjaarId,
    booked_on: Date,
    description: Vec<u8>,
    account: AccountId,
    cents: i64,
    #[db(json)]
    documents: Vec<i64>,
}

impl Relatie {
    /// Adds a relatie to the actor's vereniging.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `name` when it
    /// is blank, and a [`KeyError`](encryption::KeyError).
    pub async fn add(actor: &User, form: RelatieForm<'_>) -> laravel::Result<Self> {
        Self::add_of(actor, form, None).await
    }

    /// Adds a relatie, of `user` when given.
    async fn add_of(actor: &User, form: RelatieForm<'_>, user: Option<UserId>) -> laravel::Result<Self> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let vereniging = actor.vereniging_id;
        let name = required(form.name)?;
        // The id comes first, because it is bound into the ciphertexts.
        let id = db::query!("SELECT nextval('relaties_id_seq')")
            .scalar::<RelatieId>()
            .await?
            .or_abort(500)?;
        let (iban, iban_index) = sealed_iban(vereniging, id, form.iban).await?;
        let added = create!(Self {
            id,
            vereniging_id: vereniging,
            kind: form.kind,
            name: encryption::encrypt(vereniging, &encryption::record("relaties", id, "name"), name.as_bytes()).await?,
            iban,
            iban_index,
            congressus_member: None,
            congressus_member_index: None,
            user_id: user,
            inactive: false,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::RelatieAdded, id.into(), None).await?;

        Ok(added)
    }

    /// Finds a relatie of the actor's vereniging and locks it for the change.
    ///
    /// # Errors
    ///
    /// Returns a `404` when the vereniging has none with the id.
    pub async fn of(actor: &User, id: RelatieId) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Renames the relatie and sets its kind and IBAN.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, a validation error on `name` when it
    /// is blank, and a [`KeyError`](encryption::KeyError).
    pub async fn change(&mut self, actor: &User, form: RelatieForm<'_>) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let name = required(form.name)?;
        let vereniging = self.vereniging_id;
        let name = encryption::encrypt(
            vereniging,
            &encryption::record("relaties", self.id, "name"),
            name.as_bytes(),
        )
        .await?;
        let (iban, iban_index) = sealed_iban(vereniging, self.id, form.iban).await?;
        let kind = form.kind;
        update!(self {
            name,
            kind,
            iban,
            iban_index,
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::RelatieChanged, self.id.into(), None).await
    }

    /// Erases the relatie's name, IBAN and member id and unlinks its user; its lines keep their
    /// amounts under the name [`REDACTED`].
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a [`KeyError`](encryption::KeyError).
    // NOTE: AVG art. 17 lid 1 onder a: a name no longer needed is erased; the bookkeeping keeps the
    // amounts under BW 2:10 lid 3, which needs no name of a person.
    pub async fn forget(&mut self, actor: &User) -> laravel::Result<()> {
        actor.authorize(LedgerPolicy::configure, ()).await?;
        let name = encryption::encrypt(
            self.vereniging_id,
            &encryption::record("relaties", self.id, "name"),
            REDACTED.as_bytes(),
        )
        .await?;
        update!(self {
            name,
            iban: None,
            iban_index: None,
            congressus_member: None,
            congressus_member_index: None,
            member_number: None,
            user_id: None,
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::RelatieForgotten, self.id.into(), None).await
    }

    /// Decrypts the relatie's name.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the name does not decrypt for this relatie.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        let record = encryption::record("relaties", self.id, "name");
        encryption::decrypt_text(self.vereniging_id, &record, &self.name).await
    }

    /// Decrypts the relatie's IBAN, if it has one.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when the IBAN does not decrypt for this relatie.
    pub async fn decrypt_iban(&self) -> laravel::Result<Option<String>> {
        let Some(iban) = &self.iban else { return Ok(None) };
        let record = encryption::record("relaties", self.id, "iban");
        encryption::decrypt_text(self.vereniging_id, &record, iban)
            .await
            .map(Some)
    }

    /// Keeps the relatie of a Congressus member as the member sync reads it: finds it by the member id,
    /// else by the member's user, else adds it as a lid; takes the name, the member number and the
    /// IBAN Congressus holds, links `user` when the relatie has none, and marks it active.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) and the database's error.
    // NOTE: #973 (owner, 2026-12-19): one relatie per member, unique by member id, so the sync and
    // a booking for the member find the same record.
    pub async fn keep_member(vereniging: VerenigingId, member: &Member, user: Option<UserId>) -> laravel::Result<Self> {
        let index = User::index_of_congressus_member(vereniging, member.id).await?;
        let mut found = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::congressus_member_index.eq(&index))
            .lock_for_update()
            .first()
            .await?;
        if let (None, Some(user)) = (&found, user) {
            found = Self::query()
                .filter(Self::vereniging_id.eq(vereniging) & Self::user_id.eq(user))
                .filter(Self::congressus_member_index.is_null())
                .lock_for_update()
                .first()
                .await?;
        }
        let iban = member.iban.as_deref().and_then(|typed| {
            let compact: String = typed.split_whitespace().collect();
            Iban::parse(&compact.to_ascii_uppercase()).ok()
        });
        let id = match &found {
            Some(relatie) => relatie.id,
            // The id comes first, because it is bound into the ciphertexts.
            None => db::query!("SELECT nextval('relaties_id_seq')")
                .scalar::<RelatieId>()
                .await?
                .or_abort(500)?,
        };
        let seal = async |column: &str, value: &str| {
            encryption::encrypt(
                vereniging,
                &encryption::record("relaties", id, column),
                value.as_bytes(),
            )
            .await
        };
        let Some(mut relatie) = found else {
            let (iban, iban_index) = sealed_iban(vereniging, id, iban.as_ref()).await?;
            let added = create!(Self {
                id,
                vereniging_id: vereniging,
                kind: RelatieKind::Lid,
                name: seal("name", &member.name).await?,
                iban,
                iban_index,
                congressus_member: Some(seal("congressus_member", &member.id.to_string()).await?),
                congressus_member_index: Some(index),
                member_number: match &member.username {
                    Some(number) => Some(seal("member_number", number).await?),
                    None => None,
                },
                user_id: user,
                inactive: false,
            })
            .await?;
            AuditRecord::write(None, AuditAction::RelatieAdded, id.into(), Some(MEMBER_SYNC)).await?;
            return Ok(added);
        };
        let number = relatie.decrypt_member_number().await?;
        let unchanged = !relatie.inactive
            && relatie.congressus_member_index.as_ref() == Some(&index)
            && (relatie.user_id.is_some() || user.is_none())
            && relatie.decrypt_name().await? == member.name
            && relatie.decrypt_iban().await?.as_deref() == iban.as_ref().map(Iban::as_str)
            && number == member.username;
        if unchanged {
            return Ok(relatie);
        }
        let (iban, iban_index) = sealed_iban(vereniging, id, iban.as_ref()).await?;
        let user_id = relatie.user_id.or(user);
        update!(relatie {
            name: seal("name", &member.name).await?,
            iban,
            iban_index,
            congressus_member: Some(seal("congressus_member", &member.id.to_string()).await?),
            congressus_member_index: Some(index),
            member_number: match &member.username {
                Some(number) => Some(seal("member_number", number).await?),
                None => None,
            },
            user_id,
            inactive: false,
        })
        .await?;
        AuditRecord::write(None, AuditAction::RelatieChanged, id.into(), Some(MEMBER_SYNC)).await?;

        Ok(relatie)
    }

    /// Finds the relatie of Congressus member `member`, which the member sync made.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) and the database's error.
    pub async fn for_member(vereniging: VerenigingId, member: i64) -> laravel::Result<Option<Self>> {
        let index = User::index_of_congressus_member(vereniging, member).await?;

        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::congressus_member_index.eq(index))
            .first()
            .await
    }

    /// Marks the active relaties of the Congressus members `leaving` names inactive; their lines
    /// stay.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn leave_members(vereniging: VerenigingId, leaving: Leaving<'_>) -> laravel::Result<()> {
        let mut members = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::inactive.eq(false))
            .filter(!Self::congressus_member_index.is_null());
        if let Leaving::Only(index) = leaving {
            members = members.filter(Self::congressus_member_index.eq(index));
        }
        for mut relatie in members.get().await? {
            if !relatie
                .congressus_member_index
                .as_deref()
                .is_some_and(|index| leaving.leaves(index))
            {
                continue;
            }
            let id = relatie.id;
            update!(relatie { inactive: true }).await?;
            AuditRecord::write(None, AuditAction::RelatieChanged, id.into(), Some(MEMBER_SYNC)).await?;
        }

        Ok(())
    }

    /// Decrypts the member number, if the relatie has one.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`](encryption::KeyError) when it does not decrypt for this relatie.
    pub async fn decrypt_member_number(&self) -> laravel::Result<Option<String>> {
        let Some(sealed) = &self.member_number else {
            return Ok(None);
        };
        let record = encryption::record("relaties", self.id, "member_number");
        encryption::decrypt_text(self.vereniging_id, &record, sealed)
            .await
            .map(Some)
    }

    /// Names every relatie of the vereniging, by id.
    ///
    /// # Errors
    ///
    /// Returns the database's error and a [`KeyError`](encryption::KeyError).
    pub async fn names(vereniging: VerenigingId) -> laravel::Result<HashMap<RelatieId, String>> {
        let relaties = Self::query().filter(Self::vereniging_id.eq(vereniging)).get().await?;
        let mut names = HashMap::with_capacity(relaties.len());
        for relatie in relaties {
            names.insert(relatie.id, relatie.decrypt_name().await?);
        }

        Ok(names)
    }

    /// Lists the lines of the relatie, the posted ones and those of the XAF up to the switch date,
    /// the oldest first, each with the documents of its entry.
    ///
    /// # Errors
    ///
    /// Returns the database's error and a [`KeyError`](encryption::KeyError).
    pub async fn history(&self) -> laravel::Result<Vec<HistoryLine>> {
        let (vereniging, id) = (self.vereniging_id, self.id);
        let rows = db::query!(
            "SELECT l.journal_entry_id AS entry, l.xaf_line_id AS xaf_line, l.number, l.boekjaar_id AS boekjaar,
                    l.booked_on, coalesce(e.description, x.description) AS description, l.account_id AS account,
                    l.amount AS cents,
                    (SELECT coalesce(jsonb_agg(d.id ORDER BY d.id), '[]') FROM documents d
                      WHERE d.vereniging_id = l.vereniging_id AND d.journal_entry_id = l.journal_entry_id)
                        AS documents
               FROM ledger_lines l
               LEFT JOIN journal_entries e ON e.vereniging_id = l.vereniging_id AND e.id = l.journal_entry_id
               LEFT JOIN xaf_lines x ON x.vereniging_id = l.vereniging_id AND x.id = l.xaf_line_id
              WHERE l.vereniging_id = {vereniging} AND l.relatie_id = {id}
              ORDER BY l.booked_on, l.number NULLS FIRST, l.id"
        )
        .select_as::<HistoryRow>()
        .await?;
        let mut lines = Vec::with_capacity(rows.len());
        for row in rows {
            let record = match (row.entry, row.xaf_line) {
                (Some(entry), _) => Some(encryption::record("journal_entries", entry, "description")),
                (None, line) => line.map(|line| encryption::record("xaf_lines", line, "description")),
            }
            .or_abort(500)?;
            lines.push(HistoryLine {
                entry: row.entry,
                number: row.number,
                boekjaar: row.boekjaar,
                booked_on: row.booked_on,
                description: encryption::decrypt_text(vereniging, &record, &row.description).await?,
                account: row.account,
                cents: row.cents,
                documents: row.documents,
            });
        }

        Ok(lines)
    }
}

/// Sums the open items of `vereniging` on `on` per relatie: every line up to that day on an account
/// of [`OPEN_ITEMS`], under the RGS code the boekjaar that holds `on` gives it, as the balans of that
/// boekjaar does. The lines without a relatie sum under `None`, so the sums add up to the balans
/// saldo of those accounts.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: #973 (owner, 2026-12-19): a relatie's open items are the saldo of its lines, so a
// settlement that names the same relatie nets them out.
pub async fn open_items(vereniging: VerenigingId, on: Date) -> laravel::Result<HashMap<Option<RelatieId>, Open>> {
    let [debiteuren, leden, crediteuren, declaraties] = OPEN_ITEMS.map(|code| format!("{code}%"));
    let rows = db::query!(
        "WITH open AS (
             SELECT l.relatie_id, l.amount, coalesce(s.rgs_code, a.rgs_code) AS code
               FROM ledger_lines l
               JOIN accounts a ON a.vereniging_id = l.vereniging_id AND a.id = l.account_id
               LEFT JOIN boekjaar_accounts s ON s.vereniging_id = l.vereniging_id
                                            AND s.account_id = l.account_id
                                            AND s.boekjaar_id = (SELECT y.id FROM boekjaren y
                                                                  WHERE y.vereniging_id = l.vereniging_id
                                                                    AND {on} BETWEEN y.starts_on AND y.ends_on)
              WHERE l.vereniging_id = {vereniging} AND l.booked_on <= {on})
         SELECT relatie_id,
                coalesce(sum(amount) FILTER (WHERE code LIKE {debiteuren} OR code LIKE {leden}), 0)::bigint AS receivable,
                coalesce(-sum(amount) FILTER (WHERE code LIKE {crediteuren} OR code LIKE {declaraties}), 0)::bigint
                    AS payable
           FROM open
          WHERE code LIKE {debiteuren} OR code LIKE {leden} OR code LIKE {crediteuren} OR code LIKE {declaraties}
          GROUP BY relatie_id"
    )
    .select_as::<OpenRow>()
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let open = Open {
                receivable: row.receivable,
                payable: row.payable,
            };
            (row.relatie_id, open)
        })
        .collect())
}

/// A relatie with something open on a date, or the lines without a relatie.
#[derive(Debug, Serialize)]
pub struct OpenLine {
    /// `None` for the lines without a relatie, which show as Overig.
    pub relatie: Option<RelatieId>,
    pub name: Option<String>,
    #[serde(flatten)]
    pub open: Open,
}

/// Lists what is open on `on` per relatie by name, a settled relatie left out and the lines without
/// a relatie last.
///
/// # Errors
///
/// Returns the database's error and a [`KeyError`](encryption::KeyError).
// NOTE: #963 (owner, 2026-12-19): an ALV reads who still owes the vereniging and whom it owes;
// Overig comes last so the list adds up to the balans.
pub async fn open_lines(vereniging: VerenigingId, on: Date) -> laravel::Result<Vec<OpenLine>> {
    let mut open = open_items(vereniging, on).await?;
    open.retain(|_, open| !open.settled());
    let overig = open.remove(&None);
    let ids: Vec<RelatieId> = open.keys().flatten().copied().collect();
    let relaties = Relatie::query()
        .filter(Relatie::vereniging_id.eq(vereniging) & Relatie::id.is_in(&ids))
        .get()
        .await?;
    let mut lines = Vec::with_capacity(relaties.len() + 1);
    for relatie in relaties {
        lines.push(OpenLine {
            relatie: Some(relatie.id),
            name: Some(relatie.decrypt_name().await?),
            open: open.remove(&Some(relatie.id)).or_abort(500)?,
        });
    }
    lines.sort_by_cached_key(|line| line.name.as_deref().map(str::to_lowercase));
    lines.extend(overig.map(|open| OpenLine {
        relatie: None,
        name: None,
        open,
    }));

    Ok(lines)
}

/// Names the relatie of the last line that names one on each account of the vereniging, which a
/// manual booking on that account proposes: a booking in OpenCash first, then the history of the
/// package before, then a beginbalans.
///
/// # Errors
///
/// Returns the database's error.
pub async fn last_relaties(vereniging: VerenigingId) -> laravel::Result<HashMap<AccountId, RelatieId>> {
    // The ids of the history lines ascend in the order of their file.
    let rows = db::query!(
        "SELECT DISTINCT ON (account_id) account_id, relatie_id
           FROM ledger_lines
          WHERE vereniging_id = {vereniging} AND relatie_id IS NOT NULL
          ORDER BY account_id, opening, journal_entry_id IS NULL, id DESC"
    )
    .select_as::<(AccountId, RelatieId)>()
    .await?;

    Ok(rows.into_iter().collect())
}

/// The relatie a counterparty's IBAN names, with the open saldo it has on each account, debit
/// positive.
#[derive(Debug)]
pub struct Known {
    pub relatie: RelatieId,
    pub open: Vec<(AccountId, Cents)>,
}

impl Known {
    /// Returns the account whose open item a bank line of `cents` settles: money in pays what the
    /// relatie owes, money out what the vereniging owes; the largest such item wins.
    pub fn settles(&self, cents: Cents) -> Option<AccountId> {
        self.open
            .iter()
            .filter(|(_, saldo)| saldo.cmp(&Cents::ZERO) == cents.cmp(&Cents::ZERO))
            .max_by_key(|(_, saldo)| saldo.magnitude())
            .map(|(account, _)| *account)
    }
}

#[derive(db::FromRow)]
struct KnownRow {
    relatie: RelatieId,
    iban_index: Vec<u8>,
    account_id: Option<AccountId>,
    saldo: Option<Cents>,
}

/// Finds, for each blind index of an IBAN the relaties of `vereniging` carry, the relatie it names
/// with its open items on `on`; of two relaties with one IBAN the one with something open wins,
/// then the oldest.
///
/// # Errors
///
/// Returns the database's error.
// NOTE: #973 (owner, 2026-12-19): a bank line or payment whose IBAN matches an open item's
// relatie takes that relatie by default.
pub async fn by_iban(vereniging: VerenigingId, on: Date) -> laravel::Result<HashMap<Vec<u8>, Known>> {
    let rows = db::query!(
        "WITH open AS (
             SELECT l.relatie_id, l.account_id, sum(l.amount)::bigint AS saldo
               FROM ledger_lines l
              WHERE l.vereniging_id = {vereniging} AND l.relatie_id IS NOT NULL AND l.booked_on <= {on}
              GROUP BY l.relatie_id, l.account_id
             HAVING sum(l.amount) <> 0)
         SELECT r.id AS relatie, r.iban_index, o.account_id, o.saldo
           FROM relaties r
           LEFT JOIN open o ON o.relatie_id = r.id
          WHERE r.vereniging_id = {vereniging} AND r.iban_index IS NOT NULL
          ORDER BY r.id"
    )
    .select_as::<KnownRow>()
    .await?;
    let mut found: HashMap<Vec<u8>, Known> = HashMap::new();
    for row in rows {
        let known = found.entry(row.iban_index).or_insert_with(|| Known {
            relatie: row.relatie,
            open: Vec::new(),
        });
        if known.relatie != row.relatie {
            if !known.open.is_empty() || row.account_id.is_none() {
                continue;
            }
            *known = Known {
                relatie: row.relatie,
                open: Vec::new(),
            };
        }
        if let (Some(account), Some(saldo)) = (row.account_id, row.saldo) {
            known.open.push((account, saldo));
        }
    }

    Ok(found)
}

/// Trims a name and refuses an empty one.
fn required(name: &str) -> laravel::Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        invalid!(name => "required");
    }

    Ok(name)
}

/// Encrypts an IBAN of relatie `id` with its blind index, or neither for none.
async fn sealed_iban(
    vereniging: VerenigingId,
    id: RelatieId,
    iban: Option<&Iban>,
) -> laravel::Result<(Option<Vec<u8>>, Option<Vec<u8>>)> {
    let Some(iban) = iban else { return Ok((None, None)) };
    let record = encryption::record("relaties", id, "iban");

    Ok((
        Some(encryption::encrypt(vereniging, &record, iban.as_str().as_bytes()).await?),
        Some(BankLine::index_of_counterparty(vereniging, iban.as_str()).await?),
    ))
}

impl Relatie {
    /// Finds the relatie of the seller of an e-invoice: the one with the IBAN it asks payment to,
    /// else the one with its name.
    ///
    /// # Errors
    ///
    /// Returns the database's error and a [`KeyError`](encryption::KeyError).
    pub async fn of_seller(
        vereniging: VerenigingId,
        seller: &opencash_ubl::Seller,
    ) -> laravel::Result<Option<RelatieId>> {
        if let Some(iban) = seller.account.as_deref().and_then(typed_iban) {
            let index = BankLine::index_of_counterparty(vereniging, iban.as_str()).await?;
            let found = Self::query()
                .filter(Self::vereniging_id.eq(vereniging) & Self::iban_index.eq(index))
                .order_by(Self::id)
                .first()
                .await?;
            if let Some(found) = found {
                return Ok(Some(found.id));
            }
        }
        let name = seller.name.trim().to_lowercase();
        // The oldest of two relaties with one name wins, as `by_iban` takes the oldest.
        Ok(Self::names(vereniging)
            .await?
            .into_iter()
            .filter(|(_, known)| known.trim().to_lowercase() == name)
            .map(|(id, _)| id)
            .min_by_key(|id| i64::from(*id)))
    }

    /// Returns the relatie of the seller of an e-invoice, and adds one of kind
    /// [`RelatieKind::Leverancier`] under its name and IBAN the first time.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and the errors of
    /// [`Relatie::of_seller`] and [`Relatie::add`].
    // NOTE: #973 (owner, 2026-12-19): sources fill in the relatie themselves; an e-invoice names its
    // seller (EN 16931 BT-27) and the account it asks payment to (BT-84).
    pub async fn for_seller(actor: &User, seller: &opencash_ubl::Seller) -> laravel::Result<RelatieId> {
        if let Some(found) = Self::of_seller(actor.vereniging_id, seller).await? {
            return Ok(found);
        }
        let iban = seller.account.as_deref().and_then(typed_iban);
        let form = RelatieForm {
            name: &seller.name,
            kind: RelatieKind::Leverancier,
            iban: iban.as_ref(),
        };

        Ok(Self::add(actor, form).await?.id)
    }

    /// Returns the relatie of `user`, a member of the actor's vereniging, and adds one of kind
    /// [`RelatieKind::Lid`] under the member's name the first time a booking needs it.
    ///
    /// # Errors
    ///
    /// Returns a `403` when `actor` is not the penningmeester, and a [`KeyError`](encryption::KeyError).
    // NOTE: #973 (owner, 2026-12-19): a member becomes a relatie the first time a booking needs one,
    // and a relatie is unique per user, so a declaratie and its payout name the same one.
    pub async fn for_user(actor: &User, user: &User) -> laravel::Result<RelatieId> {
        let found = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::user_id.eq(user.id))
            .first()
            .await?;
        if let Some(found) = found {
            return Ok(found.id);
        }
        // NOTE: #995 (owner, 2026-12-19): the member sync made the member's relatie by member id
        // before the user existed; that relatie becomes the user's, never a second one.
        if let Some(index) = &user.congressus_member_index {
            let synced = Self::query()
                .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::congressus_member_index.eq(index.clone()))
                .filter(Self::user_id.is_null())
                .first()
                .await?;
            if let Some(mut synced) = synced {
                let id = synced.id;
                update!(synced { user_id: Some(user.id) }).await?;
                AuditRecord::write(Some(actor.id), AuditAction::RelatieChanged, id.into(), None).await?;
                return Ok(id);
            }
        }
        let name = user.person().await?.name;
        let form = RelatieForm {
            name: &name,
            kind: RelatieKind::Lid,
            iban: None,
        };

        Ok(Self::add_of(actor, form, Some(user.id)).await?.id)
    }
}
