// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Tests of the money arithmetic.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the reference arithmetic runs in i128, where these values cannot overflow"
)]
#![allow(clippy::unwrap_used, reason = "the test values are ones the constructors accept")]

mod amounts;
mod properties;
#[cfg(feature = "serde")]
mod serde;
