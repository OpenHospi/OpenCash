// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The contract every paged data table shares, server side (#1285).
//!
//! A list handler takes two query structs: the shared [`TableQuery`] and its own
//! `#[laravel::query]` struct with `#[default] sort`, an enum of its sortable columns whose
//! `#[default]` variant is the default sort, and its facets, each a `#[default]` `Vec<T>` read from
//! `name[]=value` pairs. It filters its rows with one [`Facet<T>`] per facet ([`Facet::of`] for a
//! `laravel::Enum`, [`Facet::new`] with the options of the data, such as the kostenplaatsen in use),
//! counts every facet over the rows the search and the other facets keep ([`others`]), sorts with
//! [`TableQuery::sorted`] and [`Sorted::sort_by`], and hands [`TableQuery::page`] the sorted rows.
//! The page renders the rows of the page as `rows` and the returned state as `table`:
//!
//! ```json
//! { "page": { "current": 1, "last": 3, "total": 120, "perPage": 50 },
//!   "query": { "zoek": null, "sort": "naam", "dir": "asc" },
//!   "facets": { "soort": { "picked": ["lid"], "counts": { "lid": 98, "sponsor": 4 } } } }
//! ```
//!
//! `resources/js/components/data-table/` reads that shape and writes the same query string back.

use laravel::Enum;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The direction a column sorts in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    #[default]
    Asc,
    Desc,
}

/// The search, the direction and the page of a data table; a bad value falls back to its default.
#[laravel::query]
pub struct TableQuery {
    #[validate(max_length(200))]
    pub zoek: Option<String>,
    pub dir: Option<Dir>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    #[default = 50]
    #[validate(min_value(10), max_value(100))]
    pub per_page: u64,
}

/// The column a table sorts on and its direction.
pub struct Sorted<S> {
    pub column: S,
    pub dir: Dir,
}

impl<S> Sorted<S> {
    /// Sorts rows by `key` in the direction; rows with the same key keep their order.
    pub fn sort_by<T, K: Ord>(&self, rows: &mut [T], mut key: impl FnMut(&T) -> K) {
        match self.dir {
            Dir::Asc => rows.sort_by_cached_key(key),
            Dir::Desc => rows.sort_by_cached_key(|row| std::cmp::Reverse(key(row))),
        }
    }
}

impl TableQuery {
    /// The search, trimmed, when there is one.
    pub fn search(&self) -> Option<&str> {
        self.zoek.as_deref().map(str::trim).filter(|search| !search.is_empty())
    }

    /// Sorts on `column`, in the asked direction or the list's own `default`.
    pub fn sorted<S>(&self, column: S, default: Dir) -> Sorted<S> {
        Sorted {
            column,
            dir: self.dir.unwrap_or(default),
        }
    }

    /// The rows of the asked page and the state the page renders as `table`.
    ///
    /// # Errors
    ///
    /// Returns an error when the page or its size does not fit in a `usize`.
    pub fn page<T, S: Serialize>(
        &self,
        rows: Vec<T>,
        sorted: &Sorted<S>,
        facets: Map<String, Value>,
    ) -> laravel::Result<(Vec<T>, Value)> {
        let total = u64::try_from(rows.len())?;
        let skip = usize::try_from(self.page.saturating_sub(1).saturating_mul(self.per_page))?;
        let rows: Vec<T> = rows
            .into_iter()
            .skip(skip)
            .take(usize::try_from(self.per_page)?)
            .collect();
        let last = total.div_ceil(self.per_page).max(1);
        let state = json!({
            "page": { "current": self.page, "last": last, "total": total, "perPage": self.per_page },
            "query": { "zoek": self.search(), "sort": sorted.column, "dir": sorted.dir },
            "facets": facets,
        });
        Ok((rows, state))
    }
}

/// One facet of a table: its options, the values the user picked and how many rows have each.
pub struct Facet<T> {
    picked: Vec<T>,
    options: Vec<T>,
    counts: Vec<u64>,
}

impl<T: Enum + Copy + PartialEq + Serialize> Facet<T> {
    /// A facet over every variant of an enum, with these values picked.
    pub fn of(picked: Vec<T>) -> Self {
        Self::new(picked, T::VARIANTS.to_vec())
    }
}

impl<T: Copy + PartialEq + Serialize> Facet<T> {
    /// A facet over `options`, in their order, with these values picked; nothing picked keeps every
    /// row.
    pub fn new(picked: Vec<T>, options: Vec<T>) -> Self {
        let counts = vec![0; options.len()];
        Self {
            picked,
            options,
            counts,
        }
    }

    /// This facet with `default` picked when the query names no value.
    #[must_use]
    pub fn or(mut self, default: &[T]) -> Self {
        if self.picked.is_empty() {
            self.picked = default.to_vec();
        }
        self
    }

    /// Whether the user picked a value.
    pub fn picked(&self) -> bool {
        !self.picked.is_empty()
    }

    /// Whether a row with these values passes the facet.
    pub fn keeps(&self, values: &[T]) -> bool {
        self.picked.is_empty() || values.iter().any(|value| self.picked.contains(value))
    }

    /// Counts the values of a row the search and every other facet keep.
    pub fn count(&mut self, values: &[T]) {
        for value in values {
            if let Some(at) = self.options.iter().position(|option| option == value) {
                self.counts[at] += 1;
            }
        }
    }

    /// The picked values and the count of each option, as the toolbar reads them.
    pub fn json(&self) -> Value {
        let counts: Map<String, Value> = self
            .options
            .iter()
            .zip(&self.counts)
            .filter_map(|(option, count)| key(option).map(|key| (key, json!(count))))
            .collect();
        json!({ "picked": self.picked, "counts": counts })
    }
}

/// The text of a facet value in the query string and the counts.
fn key(value: &impl Serialize) -> Option<String> {
    match serde_json::to_value(value) {
        Ok(Value::String(text)) => Some(text),
        Ok(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

/// Whether every facet but the one at `facet` keeps a row, so that facet counts it.
pub fn others(keeps: &[bool], facet: usize) -> bool {
    keeps.iter().enumerate().all(|(at, keeps)| at == facet || *keeps)
}

/// The sort key of a text as a person reads it: case and accents do not count, and a run of digits
/// counts by its value, so "Voorbeeld 4" comes before "Voorbeeld 12" and "École" beside "ecole".
// NOTE: the same order as an ICU collation with numeric ordering (kn-true); the names are encrypted,
// so they are sorted here after decryption, never by PostgreSQL.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Natural(Vec<Part>);

/// A piece of a [`Natural`] key; a number sorts before text, as in ICU.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    /// The digits without leading zeros, compared by count first and so by value.
    Number(usize, String),
    Text(String),
}

/// The [`Natural`] sort key of `text`.
pub fn natural(text: &str) -> Natural {
    let mut parts = Vec::new();
    let mut digits = String::new();
    let mut letters = String::new();
    let number = |digits: &mut String, parts: &mut Vec<Part>| {
        let value = digits.trim_start_matches('0').to_owned();
        parts.push(Part::Number(value.len(), value));
        digits.clear();
    };
    for c in text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
    {
        if c.is_ascii_digit() {
            if !letters.is_empty() {
                parts.push(Part::Text(std::mem::take(&mut letters)));
            }
            digits.push(c);
        } else {
            if !digits.is_empty() {
                number(&mut digits, &mut parts);
            }
            letters.push(c);
        }
    }
    if !digits.is_empty() {
        number(&mut digits, &mut parts);
    }
    if !letters.is_empty() {
        parts.push(Part::Text(letters));
    }
    Natural(parts)
}
