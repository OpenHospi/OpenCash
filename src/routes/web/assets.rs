// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Fixed assets and their depreciation.

use laravel::prelude::*;

use crate::http::handlers::{asset_depreciations, asset_disposals, asset_settings, assets};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/vaste-activa", assets::index);
    route.post("/vaste-activa", assets::store);
    route.delete("/vaste-activa/{asset}", assets::destroy);
    route.post("/vaste-activa/{asset}/afvoering", asset_disposals::store);
    route.post("/vaste-activa/afschrijving", asset_depreciations::store);
    route.put("/settings/vaste-activa", asset_settings::update);
}
