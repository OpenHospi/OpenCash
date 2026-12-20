// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The sessions a user is signed in with, as the session table records them.

use laravel::db;
use laravel::time::{SignedDuration, Timestamp};

use crate::models::User;

/// A session of a user that may still be signed in: the browser it last came from and when.
pub struct UserSession {
    pub id: String,
    pub user_agent: Option<String>,
    pub last_activity: Timestamp,
}

impl UserSession {
    /// Returns the sessions of `user` that were active within `idle` and after the user last ended
    /// every session, the most recent first.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    // NOTE: laravel-rust 0.4 session.md, "The database session table": each row records the user,
    // the user agent and the last activity of the session's most recent request.
    pub async fn of(user: &User, idle: SignedDuration) -> laravel::Result<Vec<Self>> {
        let since = laravel::now().timestamp() - idle;
        let since = user.sessions_ended_at.map_or(since, |ended| ended.max(since));
        let rows = db::query!(
            "SELECT id, user_agent, last_activity FROM sessions
              WHERE user_id = {user.id} AND last_activity > {since}
              ORDER BY last_activity DESC"
        )
        .select()
        .await?;

        rows.iter()
            .map(|row| {
                Ok(Self {
                    id: row.try_get("id")?,
                    user_agent: row.try_get("user_agent")?,
                    last_activity: row.try_get("last_activity")?,
                })
            })
            .collect()
    }
}
