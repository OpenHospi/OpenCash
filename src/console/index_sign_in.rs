// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::console::{Console, command};
use laravel::model::update;

use crate::encryption;
use crate::models::{User, VerenigingId};

/// Give every user of a vereniging that has none the platform-wide index the sign-in screen finds
/// them by.
#[command("users:index-sign-in")]
async fn index_sign_in(
    /// The id of the vereniging.
    vereniging: VerenigingId,
    console: &mut Console,
) -> laravel::Result<u8> {
    let indexed = vereniging
        .scope(async || {
            let users = User::query().filter(User::sign_in_index.is_null()).get().await?;
            for user in &users {
                let index = encryption::sign_in_index(&user.person().await?.email).await?;
                update!(User::query().filter(User::id.eq(user.id)) { sign_in_index: Some(index) }).await?;
            }

            Ok(users.len())
        })
        .await?;
    console.success(format!("Indexed {indexed} users of vereniging `{vereniging}`."));

    Ok(0)
}
