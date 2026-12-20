// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bestuur looks up the KvK number it asks for, so it sees the registered name and place before
//! it asks the OpenCash team.

use laravel::auth::{Authenticated, Authorizable};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::http::handlers::vereniging_details;
use crate::kvk::{self, KvkAnswer, KvkNumber};
use crate::models::{KvkNumberRefusal, KvkNumberRequest, KvkNumberRequestPolicy, Signup, User};

/// The session key of the looked-up number that waits for the bestuur to confirm it.
pub const LOOKED_UP: &str = "kvk_number_lookup";

/// A number and what free.bedrijfsdata.nl said of it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LookedUp {
    pub number: KvkNumber,
    pub answer: KvkAnswer,
}

/// The number the bestuur looks up.
#[laravel::input]
#[validate(authorize(KvkNumberRequestPolicy::create))]
pub struct Lookup {
    #[validate(required.message("kvk"), digits(8).message("kvk"))]
    kvk: String,
}

/// Looks the number up at free.bedrijfsdata.nl and keeps the answer for the confirmation. A number
/// another administration holds, one the lookup does not know and a lookup that fails are refused.
// NOTE: decision on #1205 (owner, 2026-12-20); #573: one administration per KvK number
// (docs/ARCHITECTURE.md 4.3).
pub async fn store(session: Session, Valid(input): Valid<Lookup>) -> laravel::Result<Redirect> {
    let Ok(number) = KvkNumber::try_from(input.kvk) else {
        invalid!(kvk => "kvk");
    };
    if Signup::kvk_number_in_use(&number).await? {
        invalid!(kvk => KvkNumberRefusal::InUse.message());
    }
    let answer = kvk::lookup(&number).await;
    if let Some(refusal) = KvkNumberRequest::refusal(&answer) {
        invalid!(kvk => refusal.message());
    }
    session.put(LOOKED_UP, LookedUp { number, answer });

    Ok(redirect!(vereniging_details::index))
}

/// Drops a looked-up number the bestuur does not ask for.
pub async fn destroy(session: Session, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    user.authorize(KvkNumberRequestPolicy::create, ()).await?;
    session.forget(LOOKED_UP);

    Ok(redirect!(vereniging_details::index))
}
