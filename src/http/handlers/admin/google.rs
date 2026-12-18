// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::config::admin::AdminDashboard;
use crate::google_workspace::{self, Callback, SignInError};
use crate::http::handlers::admin::{sign_in, verenigingen};
use crate::models::{Admin, AdminAction, AdminAuditRecord};

/// Sends the person to Google to sign in with their Workspace account, or back to the sign-in
/// page, which says so, while admin sign-in is off.
pub async fn redirect(dashboard: Section<AdminDashboard>, session: Session) -> laravel::Result<Redirect> {
    let Some(workspace) = dashboard.workspace() else {
        return Ok(redirect!(sign_in::show));
    };
    let callback = route!(callback)?;
    let url = google_workspace::start(&session, &workspace, &callback).map_err(|_| laravel::abort(500))?;

    Ok(Redirect::to(url))
}

/// Takes the person back from Google and signs them in when their account is in an admin group.
/// Every refusal shows the same message, whatever check failed; groups Google did not give have
/// their own.
// NOTE: ASVS 5.0 6.3.8: an account outside the Workspace, with an unverified address or in no admin
// group gets one answer; the log names the check, or Google's status and reason, never the account.
pub async fn callback(
    Query(answer): Query<Callback>,
    dashboard: Section<AdminDashboard>,
    session: Session,
    inertia: Inertia,
) -> laravel::Result<Redirect> {
    let Some(workspace) = dashboard.workspace() else {
        return Ok(redirect!(sign_in::show));
    };
    let callback = route!(callback)?;
    match google_workspace::finish(&session, &answer, &workspace, &callback).await {
        Ok(identity) => {
            let now = laravel::now().timestamp();
            let admin = Admin {
                sub: identity.sub,
                email: identity.email,
                role: identity.role,
                at: now,
                seen: now,
            };
            AdminAuditRecord::record(&admin, AdminAction::SignedIn, None).await?;
            admin.start(&session)?;
            Ok(redirect!(verenigingen::index))
        }
        Err(SignInError::Denied) => Ok(redirect!(sign_in::show)),
        Err(error @ SignInError::GroupsUnread(_)) => {
            tracing::warn!(reason = %error, "admin sign-in: no groups");
            inertia.flash("signIn", "groups");
            Ok(redirect!(sign_in::show))
        }
        Err(SignInError::Unreachable(_)) => {
            tracing::warn!("admin sign-in: Google could not be reached");
            inertia.flash("signIn", "unavailable");
            Ok(redirect!(sign_in::show))
        }
        Err(error) => {
            tracing::warn!(reason = %error, "admin sign-in refused");
            inertia.flash("signIn", "refused");
            Ok(redirect!(sign_in::show))
        }
    }
}
