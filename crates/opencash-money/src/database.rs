// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Cents as a `bigint` column of Laravel for Rust: bound as its `i64`, decoded through
//! [`Cents::new`], so a stored `i64::MIN` fails the read.

use laravel::db::{Decode, Nullable, Row, Value};
use laravel::model::{Numeric, Ordered};

use crate::Cents;

impl Nullable for Cents {
    fn null() -> Value<'static> {
        i64::null()
    }
}

impl From<Cents> for Value<'_> {
    fn from(cents: Cents) -> Self {
        <Self as From<i64>>::from(cents.get())
    }
}

impl From<&Cents> for Value<'_> {
    fn from(cents: &Cents) -> Self {
        <Self as From<i64>>::from(cents.get())
    }
}

impl From<&&Cents> for Value<'_> {
    fn from(cents: &&Cents) -> Self {
        <Self as From<i64>>::from(cents.get())
    }
}

impl Decode for Cents {
    fn decode(row: &Row, index: usize) -> laravel::Result<Self> {
        Ok(Self::new(i64::decode(row, index)?)?)
    }
}

impl Numeric for Cents {
    type Sum = <i64 as Numeric>::Sum;
}

impl Ordered for Cents {
    type Value = Self;
}
