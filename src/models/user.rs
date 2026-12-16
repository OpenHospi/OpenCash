// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::Authorizable;
use laravel::mail::Address;
use laravel::model::model;

use crate::models::{Role, VerenigingId};

super::id! {
    /// Identifies a user.
    UserId
}

/// A person's account in one vereniging.
#[model]
pub struct User {
    pub id: UserId,
    #[default]
    pub vereniging_id: VerenigingId,
    pub name: String,
    pub email: String,
}

impl Authorizable for User {}

impl User {
    /// Returns the role the user holds in the whole vereniging, outside any commissie.
    ///
    /// # Errors
    ///
    /// Returns the database's error.
    pub async fn vereniging_role(&self) -> laravel::Result<Option<Role>> {
        Role::query()
            .filter(Role::vereniging_id.eq(self.vereniging_id))
            .filter(Role::user_id.eq(self.id))
            .filter(Role::commissie_id.is_null())
            .first()
            .await
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}
