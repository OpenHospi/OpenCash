// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging's own details: its name and the address for notices, which the bestuur changes,
//! and its KvK number, which only the OpenCash team changes.

use laravel::auth::policy;
use laravel::mail::Address;
use laravel::model::update;

use crate::encryption;
use crate::mail::{VerenigingDetailsMail, VerenigingDetailsNotice};
use crate::models::{AuditAction, AuditRecord, Locale, MailKind, User, Vereniging};

pub struct VerenigingPolicy;

#[policy]
impl VerenigingPolicy {
    /// Allows the penningmeester and the other bestuursleden.
    // NOTE: decision on #1091 (owner, 2026-12-20): the bestuur changes the name and the address for
    // notices; nobody changes the KvK number, which holds one administration.
    pub async fn update(user: &User) -> laravel::Result<bool> {
        Ok(user.role().await?.is_some_and(|role| role.kind.is_bestuur()))
    }
}

impl Vereniging {
    /// Changes the name and the address for notices of `actor`'s vereniging, with an audit record,
    /// and tells every bestuurslid, the address for notices and, when it changed, the old address what
    /// changed. Returns whether anything changed.
    ///
    /// # Errors
    ///
    /// Returns the database's error, the encryption's error and the queue's error.
    pub async fn change_details(actor: &User, name: &str, notices: &str) -> laravel::Result<bool> {
        let mut vereniging = Self::query()
            .filter(Self::id.eq(actor.vereniging_id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let name_changed = vereniging.name != name;
        let old_notices = vereniging.decrypt_role_address().await?;
        let notices_changed = old_notices.as_deref() != Some(notices);
        if !name_changed && !notices_changed {
            return Ok(false);
        }
        let record = encryption::record("verenigingen", vereniging.id, "role_address");
        let role_address = Some(encryption::encrypt(vereniging.id, &record, notices.as_bytes()).await?);
        let name = name.to_owned();
        update!(vereniging { name, role_address }).await?;
        AuditRecord::write(
            Some(actor.id),
            AuditAction::VerenigingDetailsChanged,
            actor.vereniging_id.into(),
            None,
        )
        .await?;

        VerenigingDetailsNotice {
            vereniging: actor.vereniging_id,
            actor: actor.id,
            name: name_changed,
            notices: notices_changed,
            kvk: false,
        }
        .dispatch()
        .await?;
        // NOTE: decision on #1091 (2026-12-20); ASVS 5.0 6.3.7 applied to the vereniging's contact:
        // the address that stops hearing the notices hears of the change, so a takeover is noticed.
        if let Some(old) = old_notices.filter(|_| notices_changed)
            && let Some(pending) = MailKind::VerenigingDetailsChanged(vereniging.id)
                .to(Address::new(old))
                .await?
        {
            let actor_name = actor.person().await?.name;
            let changed = [(name_changed, "name"), (notices_changed, "notices")]
                .into_iter()
                .filter_map(|(changed, key)| changed.then_some(key))
                .collect();
            pending
                .send(VerenigingDetailsMail::new(
                    Locale::default(),
                    &actor_name,
                    &vereniging.name,
                    changed,
                )?)
                .await?;
        }

        Ok(true)
    }
}
