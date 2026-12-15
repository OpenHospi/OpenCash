// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! Tests of the money arithmetic.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the reference arithmetic runs in i128, where these values cannot overflow"
)]
#![allow(clippy::unwrap_used, reason = "the test values are ones the constructors accept")]

mod amounts;
mod properties;
