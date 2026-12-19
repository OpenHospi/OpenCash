// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The chart of accounts and the bank accounts.

use laravel::prelude::*;

use crate::http::handlers::{account_number_length, accounts, bank_accounts, chart_of_accounts, rgs_moves};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/rekeningschema", chart_of_accounts::index);
    route.post("/settings/rekeningschema/overstap", rgs_moves::store);
    route.put("/settings/rekeningschema/nummerlengte", account_number_length::update);
    route.post("/accounts", accounts::store);
    route.patch("/accounts/{account}", accounts::update);
    route.get("/settings/bankrekeningen", bank_accounts::index);
    route.post("/settings/bankrekeningen", bank_accounts::store);
    route.put("/settings/bankrekeningen/{bank}", bank_accounts::update);
}
