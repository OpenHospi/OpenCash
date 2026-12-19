// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The boekjaren and their exports.

use laravel::prelude::*;

use crate::http::handlers::{boekjaar_adoptions, boekjaar_closings, boekjaar_reopenings, boekjaren, exports};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/boekjaren", boekjaren::index);
    route.post("/settings/boekjaren", boekjaren::store);
    route.post("/settings/boekjaren/{boekjaar}/afsluiting", boekjaar_closings::store);
    route.post("/settings/boekjaren/{boekjaar}/heropening", boekjaar_reopenings::store);
    route.post("/settings/boekjaren/{boekjaar}/vaststelling", boekjaar_adoptions::store);
    route.get("/settings/export", exports::index);
    route.get("/exports/{boekjaar}", exports::show);
}
