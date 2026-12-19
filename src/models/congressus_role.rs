// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Roles proposed from Congressus groups (`docs/ARCHITECTURE.md` 4.4, "Rollen uit
//! Congressus-groepen"; #56). A group or folder mapped by its API id proposes a role for each
//! running membership; a proposal grants nothing until a person confirms it.

use laravel::auth::Authorizable;
use laravel::db;
use laravel::errors::Status;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::congressus::Congressus;
use crate::congressus::groups::{self, Membership, Source};
use crate::encryption::{self, KeyError};
use crate::models::{
    AuditAction, AuditRecord, CongressusKey, Grant, Invitation, InvitationError, Person, Role, RoleError, RoleKind,
    RolePolicy, User, UserId, VerenigingId, today,
};

/// The role a mapped group proposes for its members; the penningmeester follows from a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MappedRole {
    Bestuur,
    Kascommissie,
}

/// The role a proposal offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProposedRole {
    Penningmeester,
    Bestuur,
    Kascommissie,
}

/// What a person decided about a proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProposalOutcome {
    Confirmed,
    Dismissed,
}

/// Where a mapping takes its memberships from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MappedSource {
    /// One group.
    Group(i64),
    /// A folder, whose current groups count, those of its sub-folders included.
    Folder(i64),
}

/// A Congressus group or folder whose memberships propose a role.
#[model]
pub struct CongressusRoleMapping {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub group_id: Option<i64>,
    pub folder_id: Option<i64>,
    pub kind: MappedRole,
    /// The group's or folder's name when it was mapped, encrypted.
    pub label: Vec<u8>,
    /// For a bestuur mapping, the membership functions that propose the penningmeester, a JSON
    /// array, encrypted.
    pub penningmeester_functions: Option<Vec<u8>>,
    pub mapped_by: UserId,
    #[default]
    pub mapped_at: Timestamp,
}

/// A role proposed for a member of a mapped group, until a person confirms or dismisses it.
#[model]
pub struct CongressusRoleProposal {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub mapping_id: i64,
    pub membership_id: i64,
    pub member_id: i64,
    pub kind: ProposedRole,
    /// The start of the membership's group, or else of the membership: the default ALV date of a
    /// kascommissie role.
    pub starts_on: Option<Date>,
    /// The member's name, encrypted.
    pub name: Vec<u8>,
    /// The user the member is, when OpenCash knows one.
    pub user_id: Option<UserId>,
    /// Whether `user_id` was found by the e-mail address only, which the page says.
    #[default]
    pub by_email: bool,
    pub outcome: Option<ProposalOutcome>,
    pub decided_by: Option<UserId>,
    pub decided_at: Option<Timestamp>,
    #[default]
    pub proposed_at: Timestamp,
    /// For a confirmed proposal, the day OpenCash found the membership behind it ended.
    #[default]
    pub ended_on: Option<Date>,
}

/// Why a proposal cannot be confirmed.
#[derive(Debug, thiserror::Error, Status)]
pub enum ProposalError {
    /// The member has no e-mail address in Congressus, so no invitation can go out.
    #[error("the member has no e-mail address")]
    #[status(422)]
    NoEmail,
    /// A kascommissie role needs the date the ALV appointed it.
    #[error("the kascommissie role needs its appointment date")]
    #[status(422)]
    NoAppointment,
    /// Nobody confirms the own appointment as penningmeester.
    #[error("nobody confirms the own appointment")]
    #[status(403)]
    Own,
}

impl CongressusRoleMapping {
    /// Maps a Congressus group or folder to a role.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is the penningmeester, a [`KeyError`], and the database's
    /// refusal of a group or folder mapped twice.
    pub async fn add(actor: &User, source: MappedSource, kind: MappedRole, label: &str) -> laravel::Result<Self> {
        actor.authorize(RolePolicy::change, ()).await?;
        let vereniging = actor.vereniging_id;
        let id = db::query!("SELECT nextval('congressus_role_mappings_id_seq')")
            .scalar::<i64>()
            .await?
            .or_abort(500)?;
        let (group_id, folder_id) = match source {
            MappedSource::Group(group) => (Some(group), None),
            MappedSource::Folder(folder) => (None, Some(folder)),
        };
        let mapping = create!(CongressusRoleMapping {
            id,
            vereniging_id: vereniging,
            group_id,
            folder_id,
            kind,
            label: encryption::encrypt(
                vereniging,
                &format!("congressus_role_mappings/{id}/label"),
                label.trim().as_bytes()
            )
            .await?,
            penningmeester_functions: None,
            mapped_by: actor.id,
        })
        .await?;
        AuditRecord::write(Some(actor.id), AuditAction::CongressusMappingAdded, mapping.id, None).await?;

        Ok(mapping)
    }

    /// Removes a mapping with the proposals it made; the roles confirmed stay.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is the penningmeester, and a `404` for a mapping of another
    /// vereniging or none.
    pub async fn remove(actor: &User, id: i64) -> laravel::Result<()> {
        actor.authorize(RolePolicy::change, ()).await?;
        let mapping = Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .first_or_fail()
            .await?;
        mapping.delete().await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusMappingRemoved, id, None).await
    }

    /// Decrypts the group's or folder's name.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when it does not decrypt for this mapping.
    pub async fn decrypt_label(&self) -> laravel::Result<String> {
        self.open("label", &self.label).await
    }

    /// Decrypts the functions that propose the penningmeester; empty when none is picked.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when they do not decrypt for this mapping.
    pub async fn decrypt_functions(&self) -> laravel::Result<Vec<String>> {
        let Some(sealed) = &self.penningmeester_functions else {
            return Ok(Vec::new());
        };
        let plain = self.open("penningmeester_functions", sealed).await?;

        serde_json::from_str(&plain).map_err(|_| KeyError::Undecryptable.into())
    }

    async fn open(&self, column: &str, sealed: &[u8]) -> laravel::Result<String> {
        let record = format!("congressus_role_mappings/{}/{column}", self.id);
        let plain = encryption::decrypt(self.vereniging_id, &record, sealed).await?;

        String::from_utf8(plain).map_err(|_| KeyError::Undecryptable.into())
    }

    /// Returns the actor's mapping `id`.
    ///
    /// # Errors
    ///
    /// Returns a `404` for a mapping of another vereniging or none.
    pub async fn of(actor: &User, id: i64) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id))
            .first_or_fail()
            .await
    }

    /// Sets the membership functions of a bestuur mapping that propose the penningmeester; none
    /// proposes nobody.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is the penningmeester, a `404` for a mapping of another
    /// vereniging or none, a `422` for a kascommissie mapping, and a [`KeyError`].
    // NOTE: docs/ARCHITECTURE.md 4.5 allows several penningmeesters, so every picked function
    // proposes one (#1013).
    pub async fn pick_functions(actor: &User, id: i64, functions: &[String]) -> laravel::Result<()> {
        actor.authorize(RolePolicy::change, ()).await?;
        let mut mapping = Self::of(actor, id).await?;
        (mapping.kind == MappedRole::Bestuur).then_some(()).or_abort(422)?;
        let mut picked: Vec<&str> = functions
            .iter()
            .map(|function| function.trim())
            .filter(|f| !f.is_empty())
            .collect();
        picked.sort_unstable();
        picked.dedup();
        let sealed = if picked.is_empty() {
            None
        } else {
            Some(
                encryption::encrypt(
                    mapping.vereniging_id,
                    &format!("congressus_role_mappings/{id}/penningmeester_functions"),
                    &serde_json::to_vec(&picked)?,
                )
                .await?,
            )
        };
        update!(mapping {
            penningmeester_functions: sealed
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusMappingChanged, id, None).await
    }

    /// Moves a group mapping to `group`, the group of a new year the page suggested.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is the penningmeester, a `404` for a mapping of another
    /// vereniging or none, a `422` for a folder mapping, and a [`KeyError`].
    pub async fn move_to(actor: &User, id: i64, group: &Source) -> laravel::Result<()> {
        actor.authorize(RolePolicy::change, ()).await?;
        let mut mapping = Self::of(actor, id).await?;
        mapping.group_id.or_abort(422)?;
        let label = encryption::encrypt(
            mapping.vereniging_id,
            &format!("congressus_role_mappings/{id}/label"),
            group.name.as_bytes(),
        )
        .await?;
        update!(mapping {
            group_id: Some(group.id),
            label,
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusMappingChanged, id, None).await
    }

    /// Returns the memberships of the mapped group while it runs, or of the current groups in the
    /// mapped folder and its sub-folders, each with its group's start.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::congressus::CongressusError`] when Congressus does not answer.
    pub async fn memberships(&self, congressus: &Congressus, today: Date) -> laravel::Result<Vec<Membership>> {
        let groups = match (self.group_id, self.folder_id) {
            (Some(group), _) => congressus
                .group(group)
                .await?
                .filter(|group| group.runs_on(today))
                .into_iter()
                .collect(),
            (None, Some(folder)) => {
                let folders = congressus.folder_tree(folder).await?;
                if folders.is_empty() {
                    Vec::new()
                } else {
                    let listed = congressus.groups(&folders).await?.items;
                    let ids: Vec<i64> = groups::current(&listed, today).iter().map(|group| group.id).collect();
                    listed.into_iter().filter(|group| ids.contains(&group.id)).collect()
                }
            }
            (None, None) => Vec::new(),
        };
        if groups.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<i64> = groups.iter().map(|group| group.id).collect();
        let mut memberships = congressus.group_memberships(&ids).await?.items;
        for membership in &mut memberships {
            membership.group_start = groups
                .iter()
                .find(|group| group.id == membership.group_id)
                .and_then(|group| group.start);
        }

        Ok(memberships)
    }
}

impl CongressusRoleProposal {
    /// Reads the memberships of every mapped group that run today and proposes the role each one
    /// gives, unless the member already holds it or it was proposed before. Returns how many new
    /// proposals there are.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` is the penningmeester, a `404` without a Congressus API key,
    /// a [`crate::congressus::CongressusError`] when Congressus does not answer, and a [`KeyError`].
    // NOTE: ASVS 5.0 8.2.1 and docs/ARCHITECTURE.md 4.4: a membership only proposes, so a change in
    // Congressus never grants access by itself.
    pub async fn sync(actor: &User) -> laravel::Result<u64> {
        actor.authorize(RolePolicy::change, ()).await?;
        let vereniging = actor.vereniging_id;
        let congressus = CongressusKey::of(vereniging).await?.or_abort(404)?.api().await?;
        let today = today()?;
        let mappings = CongressusRoleMapping::query()
            .filter(CongressusRoleMapping::vereniging_id.eq(vereniging))
            .order_by(CongressusRoleMapping::id)
            .get()
            .await?;
        let mut proposed = 0;
        for mapping in &mappings {
            let memberships = mapping.memberships(&congressus, today).await?;
            proposed += Self::propose(&congressus, mapping, &memberships, today).await?;
        }

        Ok(proposed)
    }

    /// Proposes the role `mapping` gives for each of `memberships` that runs on `today`, unless the
    /// member already holds it or it was proposed before. Returns how many new proposals there are.
    ///
    /// # Errors
    ///
    /// Returns a [`crate::congressus::CongressusError`] when Congressus does not answer, a
    /// [`KeyError`], and the database's error.
    pub(super) async fn propose(
        congressus: &Congressus,
        mapping: &CongressusRoleMapping,
        memberships: &[Membership],
        today: Date,
    ) -> laravel::Result<u64> {
        let vereniging = mapping.vereniging_id;
        let functions = mapping.decrypt_functions().await?;
        let mut proposed = 0;
        for membership in memberships {
            if !membership.runs_on(today) {
                continue;
            }
            // The member's record is read only when the member id finds no user, for the
            // e-mail address, or when a new proposal needs the name.
            let mut member = None;
            let (user, by_email) = match Self::user_of(vereniging, membership.member_id).await? {
                Some(user) => (Some(user.id), false),
                None => {
                    let read = congressus.member(membership.member_id).await?;
                    let user = match &read.email {
                        Some(email) => {
                            let index = User::index_of_email(vereniging, email).await?;
                            User::query()
                                .filter(User::vereniging_id.eq(vereniging) & User::email_index.eq(index))
                                .first()
                                .await?
                        }
                        None => None,
                    };
                    member = Some(read);
                    (user.as_ref().map(|user| user.id), user.is_some())
                }
            };
            let held = match user {
                Some(user) => Role::current()
                    .filter(Role::vereniging_id.eq(vereniging) & Role::user_id.eq(user))
                    .first()
                    .await?
                    .map(|role| role.kind),
                None => None,
            };
            let kind = match mapping.kind {
                MappedRole::Kascommissie => ProposedRole::Kascommissie,
                // NOTE: decision 2 on #56 (2026-12-19) and #1013: a picked function proposes the penningmeester,
                // who is a bestuurslid or aspirant-penningmeester first (ARCHITECTURE 4.5).
                MappedRole::Bestuur
                    if membership.has_function(&functions)
                        && matches!(held, Some(RoleKind::Bestuur | RoleKind::AspirantPenningmeester)) =>
                {
                    ProposedRole::Penningmeester
                }
                MappedRole::Bestuur => ProposedRole::Bestuur,
            };
            let holds = matches!(
                (kind, held),
                (ProposedRole::Penningmeester, Some(RoleKind::Penningmeester))
                    | (
                        ProposedRole::Bestuur,
                        Some(RoleKind::Bestuur | RoleKind::Penningmeester)
                    )
                    | (ProposedRole::Kascommissie, Some(RoleKind::Kascommissie))
            );
            let known = Self::query()
                .filter(Self::vereniging_id.eq(vereniging))
                .filter(Self::membership_id.eq(membership.id) & Self::kind.eq(kind))
                .exists()
                .await?;
            if holds || known {
                continue;
            }
            let member = match member {
                Some(member) => member,
                None => congressus.member(membership.member_id).await?,
            };
            let id = db::query!("SELECT nextval('congressus_role_proposals_id_seq')")
                .scalar::<i64>()
                .await?
                .or_abort(500)?;
            let record = format!("congressus_role_proposals/{id}/name");
            create!(CongressusRoleProposal {
                id,
                vereniging_id: vereniging,
                mapping_id: mapping.id,
                membership_id: membership.id,
                member_id: membership.member_id,
                kind,
                starts_on: membership.group_start.or(membership.start),
                name: encryption::encrypt(vereniging, &record, member.name.as_bytes()).await?,
                user_id: user,
                by_email,
            })
            .await?;
            proposed += 1;
        }

        Ok(proposed)
    }

    /// Records, for each confirmed proposal of `mapping` whose member still holds its role, whether
    /// the member has a membership left in `memberships` that runs on `today`. Returns the
    /// proposals whose end it records now.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: decision 5 on #56 and ASVS 5.0 8.3.2: an ended membership only tells the penningmeester;
    // the role stays until a person changes it.
    pub(super) async fn record_ends(
        mapping: &CongressusRoleMapping,
        memberships: &[Membership],
        today: Date,
    ) -> laravel::Result<Vec<Self>> {
        let confirmed = Self::query()
            .filter(Self::vereniging_id.eq(mapping.vereniging_id) & Self::mapping_id.eq(mapping.id))
            .filter(Self::outcome.eq(ProposalOutcome::Confirmed))
            .order_by(Self::id)
            .get()
            .await?;
        let mut ended = Vec::new();
        for mut proposal in confirmed {
            let running = memberships
                .iter()
                .any(|membership| membership.member_id == proposal.member_id && membership.runs_on(today));
            match (running, proposal.ended_on) {
                (true, Some(_)) => {
                    update!(proposal { ended_on: None }).await?;
                }
                (false, None) if proposal.holds_role().await? => {
                    update!(proposal { ended_on: Some(today) }).await?;
                    ended.push(proposal);
                }
                _ => {}
            }
        }

        Ok(ended)
    }

    /// Returns the confirmed proposals of `vereniging` whose membership ended while the member
    /// still holds the role, the oldest end first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn ended_of(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        let found = Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::ended_on.is_not_null())
            .order_by(Self::ended_on)
            .order_by(Self::id)
            .get()
            .await?;
        let mut held = Vec::with_capacity(found.len());
        for proposal in found {
            if proposal.holds_role().await? {
                held.push(proposal);
            }
        }

        Ok(held)
    }

    /// Says whether the member still holds the role this proposal gave, or the penningmeester's
    /// role a bestuur membership led to.
    async fn holds_role(&self) -> laravel::Result<bool> {
        let Some(user) = Self::user_of(self.vereniging_id, self.member_id).await? else {
            return Ok(false);
        };
        let held = Role::current()
            .filter(Role::vereniging_id.eq(self.vereniging_id) & Role::user_id.eq(user.id))
            .first()
            .await?
            .map(|role| role.kind);

        Ok(matches!(
            (self.kind, held),
            (
                ProposedRole::Penningmeester | ProposedRole::Bestuur,
                Some(RoleKind::Penningmeester)
            ) | (ProposedRole::Bestuur, Some(RoleKind::Bestuur))
                | (ProposedRole::Kascommissie, Some(RoleKind::Kascommissie))
        ))
    }

    /// Returns the open proposals of the actor's vereniging, the oldest first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn open_of(vereniging: VerenigingId) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::vereniging_id.eq(vereniging) & Self::outcome.is_null())
            .order_by(Self::id)
            .get()
            .await
    }

    /// Decrypts the member's name.
    ///
    /// # Errors
    ///
    /// Returns a [`KeyError`] when it does not decrypt for this proposal.
    pub async fn decrypt_name(&self) -> laravel::Result<String> {
        let record = format!("congressus_role_proposals/{}/name", self.id);
        let plain = encryption::decrypt(self.vereniging_id, &record, &self.name).await?;

        String::from_utf8(plain).map_err(|_| KeyError::Undecryptable.into())
    }

    /// Confirms a proposal. A penningmeester is appointed at once by a bestuurslid other than the
    /// one proposed. A bestuur or kascommissie role changes the role a user holds, or goes out as an
    /// invitation that grants it once accepted, as every new role does.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may decide this proposal, [`ProposalError::Own`] for the own
    /// appointment, a `404` for an open proposal of another vereniging or none,
    /// [`InvitationError::Bestuurslid`] for a kascommissie role of a bestuurslid, the other
    /// [`ProposalError`]s, and the errors of [`Role::change`] and [`Invitation::send`].
    pub async fn confirm(actor: &User, id: i64, appointed_on: Option<Date>) -> laravel::Result<()> {
        let mut proposal = Self::locked(actor, id).await?;
        let vereniging = actor.vereniging_id;
        match proposal.kind {
            ProposedRole::Penningmeester => {
                actor.authorize(RolePolicy::appoint, ()).await?;
                let user = proposal.user_id.or_abort(404)?;
                if user == actor.id {
                    return Err(ProposalError::Own.into());
                }
                Role::appoint_penningmeester(actor, user).await?;
            }
            ProposedRole::Bestuur | ProposedRole::Kascommissie => {
                actor.authorize(RolePolicy::change, ()).await?;
                let grant = match proposal.kind {
                    ProposedRole::Kascommissie => Grant::Kascommissie {
                        appointed_on: appointed_on
                            .or(proposal.starts_on)
                            .ok_or(ProposalError::NoAppointment)?,
                    },
                    _ => Grant::Bestuur,
                };
                let user = match proposal.user_id {
                    Some(user) => Some(
                        User::query()
                            .filter(User::vereniging_id.eq(vereniging) & User::id.eq(user))
                            .first_or_fail()
                            .await?,
                    ),
                    None => None,
                };
                let held = match &user {
                    Some(user) => Role::current()
                        .filter(Role::vereniging_id.eq(vereniging) & Role::user_id.eq(user.id))
                        .first()
                        .await?
                        .map(|role| role.kind),
                    None => None,
                };
                // NOTE: BW 2:48 lid 2: the kascommissie is no part of the bestuur.
                if matches!(grant, Grant::Kascommissie { .. })
                    && matches!(held, Some(RoleKind::Penningmeester | RoleKind::Bestuur))
                {
                    return Err(InvitationError::Bestuurslid.into());
                }
                let mut user = match (user, held) {
                    (Some(user), Some(_)) => {
                        Role::change(actor, user.id, grant).await?;
                        user
                    }
                    (Some(user), None) => {
                        Invitation::send(actor, &user.person().await?, Some(grant)).await?;
                        user
                    }
                    (None, _) => {
                        let congressus = CongressusKey::of(vereniging).await?.or_abort(404)?.api().await?;
                        let member = congressus.member(proposal.member_id).await?;
                        let email = member.email.ok_or(ProposalError::NoEmail)?;
                        Invitation::send(
                            actor,
                            &Person {
                                name: member.name,
                                email: email.clone(),
                            },
                            Some(grant),
                        )
                        .await?;
                        let index = User::index_of_email(vereniging, &email).await?;
                        User::query()
                            .filter(User::vereniging_id.eq(vereniging) & User::email_index.eq(index))
                            .first_or_fail()
                            .await?
                    }
                };
                if user.congressus_member_index.is_none() {
                    user.keep_congressus_member(proposal.member_id).await?;
                }
            }
        }
        update!(proposal {
            outcome: Some(ProposalOutcome::Confirmed),
            decided_by: Some(actor.id),
            decided_at: Some(laravel::now().timestamp()),
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusRoleConfirmed, proposal.id, None).await
    }

    /// Confirms every open proposal `actor` may decide, each in its own savepoint: the
    /// penningmeester's for a holder of [`RolePolicy::appoint`] other than the one proposed, the
    /// bestuur and kascommissie roles for a holder of [`RolePolicy::change`]. A kascommissie role
    /// takes the start of its membership. Returns how many were confirmed and how many stay open
    /// because [`Self::confirm`] refused them.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may decide some proposal, a refusal of Congressus, and the
    /// database's error.
    // NOTE: owner rule of 2026-12-19 (#935): one action for what the confirming person may
    // decide; a refusal of one proposal leaves it open and never stops the others.
    pub async fn confirm_all(actor: &User) -> laravel::Result<(u64, u64)> {
        let appoints = actor.can(RolePolicy::appoint, ()).await?;
        let changes = actor.can(RolePolicy::change, ()).await?;
        (appoints || changes).then_some(()).or_abort(403)?;
        let (mut confirmed, mut open) = (0, 0);
        for proposal in Self::open_of(actor.vereniging_id).await? {
            let decides = match proposal.kind {
                ProposedRole::Penningmeester => appoints && proposal.user_id != Some(actor.id),
                ProposedRole::Bestuur | ProposedRole::Kascommissie => changes,
            };
            if !decides {
                continue;
            }
            match db::transaction(async |_| Self::confirm(actor, proposal.id, None).await).await {
                Ok(()) => confirmed += 1,
                Err(error) if Self::refused(&error) => open += 1,
                Err(error) => return Err(error),
            }
        }

        Ok((confirmed, open))
    }

    /// Whether [`Self::confirm`] refused the proposal itself, so it stays open for a person.
    fn refused(error: &laravel::Error) -> bool {
        error.downcast_ref::<ProposalError>().is_some()
            || error.downcast_ref::<InvitationError>().is_some()
            || error.downcast_ref::<RoleError>().is_some()
    }

    /// Dismisses a proposal, which the next sync does not make again.
    ///
    /// # Errors
    ///
    /// Returns a `403` unless `actor` may decide this proposal, and a `404` for an open proposal of
    /// another vereniging or none.
    pub async fn dismiss(actor: &User, id: i64) -> laravel::Result<()> {
        let mut proposal = Self::locked(actor, id).await?;
        let policy = match proposal.kind {
            ProposedRole::Penningmeester => actor.authorize(RolePolicy::appoint, ()).await,
            ProposedRole::Bestuur | ProposedRole::Kascommissie => actor.authorize(RolePolicy::change, ()).await,
        };
        policy?;
        update!(proposal {
            outcome: Some(ProposalOutcome::Dismissed),
            decided_by: Some(actor.id),
            decided_at: Some(laravel::now().timestamp()),
        })
        .await?;

        AuditRecord::write(Some(actor.id), AuditAction::CongressusRoleDismissed, proposal.id, None).await
    }

    /// Returns the user linked to a Congressus member.
    async fn user_of(vereniging: VerenigingId, member: i64) -> laravel::Result<Option<User>> {
        let index = User::index_of_congressus_member(vereniging, member).await?;

        User::query()
            .filter(User::vereniging_id.eq(vereniging) & User::congressus_member_index.eq(index))
            .first()
            .await
    }

    async fn locked(actor: &User, id: i64) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::vereniging_id.eq(actor.vereniging_id) & Self::id.eq(id) & Self::outcome.is_null())
            .lock_for_update()
            .first_or_fail()
            .await
    }
}
