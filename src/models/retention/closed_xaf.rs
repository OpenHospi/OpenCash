// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The closed file of a switch to OpenCash: the boekjaar before the first one in OpenCash, kept 7
//! years after its end and then 1 year for the export, with the same three notices before.

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;

use super::{Notice, RetentionMailing, RetentionNotice, warned};
use crate::models::xaf_switch::FileKind;
use crate::models::{AuditAction, AuditRecord, VerenigingId, XafFile, XafSwitch};

/// Sends the notices that are due for the closed files of `vereniging`, and deletes each whose day
/// passed a week after its last notice.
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
        // NOTE: BW 2:10 lid 3, AWR art. 52 lid 4; docs/ARCHITECTURE.md 4.11: 7 years, then the export year.
        let kept_until = file.ends_on.checked_add(8.years())?;
        if Notice::ThreeMonths.due_on(kept_until)? > today {
            continue;
        }
        let switch = XafSwitch::query()
            .filter(XafSwitch::vereniging_id.eq(vereniging) & XafSwitch::id.eq(file.xaf_switch_id))
            .first_or_fail()
            .await?;
        let sent = RetentionNotice::query()
            .filter(RetentionNotice::vereniging_id.eq(vereniging))
            .filter(RetentionNotice::xaf_file_id.eq(Some(file.id)))
            .get()
            .await?;
        let unsent = Notice::unsent(kept_until, today, &sent)?;
        if !unsent.is_empty() {
            let first = unsent.contains(&Notice::ThreeMonths);
            for notice in unsent {
                create!(RetentionNotice {
                    boekjaar_id: switch.boekjaar_id,
                    xaf_file_id: Some(file.id),
                    notice,
                    sent_on: today,
                })
                .await?;
            }
            RetentionMailing {
                vereniging,
                boekjaar: switch.boekjaar_id,
                first,
                xaf_file: Some(file.id),
            }
            .dispatch()
            .await?;
        }
        if today <= kept_until || !warned(&sent, today) {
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
