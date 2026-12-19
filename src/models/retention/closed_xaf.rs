// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The closed file of a switch to OpenCash: the boekjaar before the first one in OpenCash, kept 8
//! years after its end, with the same notice before.

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;

use super::{RetentionNotice, deleted_from, notice_due_on};
use crate::mail::RetentionMailing;
use crate::models::xaf_switch::FileKind;
use crate::models::{AuditAction, AuditRecord, VerenigingId, XafFile, XafSwitch};

/// Sends the notice that is due for each closed file of `vereniging`, and deletes each whose day
/// came.
///
/// # Errors
///
/// Returns the database's error.
pub(super) async fn keep_schedule(vereniging: VerenigingId, today: Date) -> laravel::Result<()> {
    let files = XafFile::query()
        .filter(XafFile::vereniging_id.eq(vereniging))
        .filter(XafFile::kind.eq(FileKind::Afgesloten))
        .get()
        .await?;
    for file in files {
        // NOTE: BW 2:10 lid 3, AWR art. 52 lid 4; docs/ARCHITECTURE.md 4.11: 7 years and one more.
        let kept_until = file.ends_on.checked_add(8.years())?;
        if notice_due_on(kept_until)? > today {
            continue;
        }
        let sent = RetentionNotice::query()
            .filter(RetentionNotice::vereniging_id.eq(vereniging))
            .filter(RetentionNotice::xaf_file_id.eq(Some(file.id)))
            .first()
            .await?;
        let sent_on = match sent {
            Some(sent) => sent.sent_on,
            None => {
                let switch = XafSwitch::query()
                    .filter(XafSwitch::vereniging_id.eq(vereniging) & XafSwitch::id.eq(file.xaf_switch_id))
                    .first_or_fail()
                    .await?;
                create!(RetentionNotice {
                    boekjaar_id: switch.boekjaar_id,
                    xaf_file_id: Some(file.id),
                    sent_on: today,
                })
                .await?;
                RetentionMailing {
                    vereniging,
                    boekjaar: switch.boekjaar_id,
                    xaf_file: Some(file.id),
                    deleted_from: deleted_from(kept_until, today)?,
                }
                .dispatch()
                .await?;
                today
            }
        };
        if today < deleted_from(kept_until, sent_on)? {
            continue;
        }
        let outcome = db::query!("SELECT erase_xaf_file({file.id}, {today})")
            .scalar::<String>()
            .await?;
        if outcome.as_deref() == Some("erased") {
            AuditRecord::write(None, AuditAction::XafFileDeleted, file.id.into(), Some("retention")).await?;
        }
    }

    Ok(())
}
