// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

mod clear_declaraties;
mod create_vereniging;
mod delete_vereniging;
mod keys;
mod verify_audit_chain;

use laravel::config::Section;
use laravel::schedule::{self, Schedule};

use crate::config::services::OpenBao;
use crate::encryption::renew_token;
use crate::models::PasskeyReset;

// The app's OpenBao token is periodic, 768 hours on the server: a daily renewal survives 31 missed
// days, and a refused one fails `schedule:run`, whose unit mails the team.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .call(async |bao: Section<OpenBao>| renew_token(&bao).await)
        .daily();
    schedule.call(PasskeyReset::expire_lapsed).hourly();
}
