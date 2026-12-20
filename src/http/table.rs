// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The contract every paged data table shares, server side (#1285).
//!
//! A list handler takes two query structs: the shared [`TableQuery`] and its own
//! `#[laravel::query]` struct with `#[default] sort`, an enum of its sortable columns whose
//! `#[default]` variant is the default sort, and its facets, each a `#[default]` `Vec<E>` of a
//! `laravel::Enum` read from `name[]=value` pairs. It filters its rows with one [`Facet<E>`] per
//! facet, counts every facet over the rows the search and the other facets keep ([`others`]),
//! sorts with [`TableQuery::sort_by`], and hands [`TableQuery::page`] the sorted rows. The page renders the rows of the page as `rows` and the
//! returned state as `table`:
//!
//! ```json
//! { "page": { "current": 1, "last": 3, "total": 120, "perPage": 50 },
//!   "query": { "zoek": null, "sort": "naam", "dir": "asc" },
//!   "facets": { "soort": { "picked": ["lid"], "counts": { "lid": 98, "sponsor": 4 } } } }
//! ```
//!
//! `resources/js/components/data-table/` reads that shape and writes the same query string back.

use laravel::Enum;
use laravel::pagination::Paginator;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The direction a column sorts in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    #[default]
    Asc,
    Desc,
}

/// The search, the sort and the page of a data table; a bad value falls back to its default.
#[laravel::query]
pub struct TableQuery {
    #[validate(max_length(200))]
    pub zoek: Option<String>,
    #[default]
    pub dir: Dir,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    #[default = 50]
    #[validate(min_value(10), max_value(100))]
    pub per_page: u64,
}

impl TableQuery {
    /// The search, trimmed, when there is one.
    pub fn search(&self) -> Option<&str> {
        self.zoek.as_deref().map(str::trim).filter(|search| !search.is_empty())
    }

    /// Sorts rows by `key` in the asked direction; rows with the same key keep their order.
    pub fn sort_by<T, K: Ord>(&self, rows: &mut [T], mut key: impl FnMut(&T) -> K) {
        match self.dir {
            Dir::Asc => rows.sort_by_cached_key(key),
            Dir::Desc => rows.sort_by_cached_key(|row| std::cmp::Reverse(key(row))),
        }
    }

    /// The rows of the asked page and the state the page renders as `table`.
    pub fn page<T: Serialize>(
        &self,
        rows: Vec<T>,
        sort: impl Serialize,
        facets: Map<String, Value>,
    ) -> laravel::Result<(Vec<T>, Value)> {
        let total = u64::try_from(rows.len())?;
        let skip = usize::try_from(self.page.saturating_sub(1).saturating_mul(self.per_page))?;
        let rows: Vec<T> = rows
            .into_iter()
            .skip(skip)
            .take(usize::try_from(self.per_page)?)
            .collect();
        let page = Paginator::new(rows, total, self.per_page, self.page);
        let state = json!({
            "page": { "current": page.current_page(), "last": page.last_page(), "total": total, "perPage": self.per_page },
            "query": { "zoek": self.search(), "sort": sort, "dir": self.dir },
            "facets": facets,
        });
        Ok((page.into_items(), state))
    }
}

/// One facet of a table: the values the user picked and how many rows have each value.
pub struct Facet<E: 'static> {
    picked: Vec<E>,
    counts: Vec<u64>,
}

impl<E: Enum + Copy + PartialEq + Serialize> Facet<E> {
    /// A facet with these values picked; nothing picked keeps every row.
    pub fn new(picked: Vec<E>) -> Self {
        Self {
            picked,
            counts: vec![0; E::VARIANTS.len()],
        }
    }

    /// A facet with these values picked, or with `default` when the query names none.
    pub fn or(picked: Vec<E>, default: &[E]) -> Self {
        Self::new(if picked.is_empty() { default.to_vec() } else { picked })
    }

    /// Whether the user picked a value.
    pub fn picked(&self) -> bool {
        !self.picked.is_empty()
    }

    /// Whether a row with these values passes the facet.
    pub fn keeps(&self, values: &[E]) -> bool {
        self.picked.is_empty() || values.iter().any(|value| self.picked.contains(value))
    }

    /// Counts the values of a row the search and every other facet keep.
    pub fn count(&mut self, values: &[E]) {
        for value in values {
            if let Some(at) = E::VARIANTS.iter().position(|variant| variant == value) {
                self.counts[at] += 1;
            }
        }
    }

    /// The picked values and the count of each value, as the toolbar reads them.
    pub fn json(&self) -> Value {
        let counts: Map<String, Value> = E::VARIANTS
            .iter()
            .zip(&self.counts)
            .filter_map(|(variant, count)| match serde_json::to_value(variant) {
                Ok(Value::String(name)) => Some((name, json!(count))),
                _ => None,
            })
            .collect();
        json!({ "picked": self.picked, "counts": counts })
    }
}

/// Whether every facet but the one at `facet` keeps a row, so that facet counts it.
pub fn others(keeps: &[bool], facet: usize) -> bool {
    keeps.iter().enumerate().all(|(at, keeps)| at == facet || *keeps)
}
