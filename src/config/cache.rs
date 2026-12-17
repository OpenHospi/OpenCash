// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::cache::{Cache, StoreConfig};
use laravel::config::{self, Env};

use super::database::CACHE_CONNECTION;

/// The cache, whose database store writes through its own connection unless `DB_CACHE_CONNECTION`
/// names another.
#[config::section]
fn cache(env: &Env) -> Cache {
    let mut cache = Cache::from_env(env);
    if let Some(StoreConfig::Database(store)) = cache.stores.get_mut("database") {
        store.connection.get_or_insert_with(|| CACHE_CONNECTION.to_owned());
    }

    cache
}
