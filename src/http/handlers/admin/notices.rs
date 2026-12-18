// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;

use crate::http::handlers::admin::verenigingen;
use crate::models::{Admin, AdminAuditRecord, AdminVereniging, VerenigingId};

#[laravel::input]
pub struct Notice {
    /// The one vereniging the notice goes to; none sends it to every vereniging.
    vereniging: Option<VerenigingId>,
    #[validate(required.message("noticeSubject"), max_length(150).message("noticeSubjectLength"))]
    subject: String,
    #[validate(required.message("noticeBody"), max_length(5000).message("noticeBodyLength"))]
    body: String,
}

// NOTE: verwerkersovereenkomst artikel 12 and 19: the stichting's bestuur informs the
// verenigingen, so another role gets a 403 before its input is read.
impl ValidatesRequest for Notice {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        Ok(Admin::of(request.session()?)?.role.decides())
    }
}

/// Sends a notice of the stichting's bestuur to one vereniging or to every vereniging. The admin
/// writes the record and the text; the app sends it within a minute.
pub async fn store(session: Session, inertia: Inertia, Valid(notice): Valid<Notice>) -> laravel::Result<Redirect> {
    let admin = Admin::of(&session)?;
    if let Some(id) = notice.vereniging {
        AdminVereniging::find(id).await?.or_abort(404)?;
    }
    AdminAuditRecord::send_notice(&admin, notice.vereniging, notice.subject.trim(), notice.body.trim()).await?;
    inertia.flash("noticeSent", true);

    Ok(match notice.vereniging {
        Some(id) => redirect!(verenigingen::show, id),
        None => redirect!(verenigingen::index),
    })
}
