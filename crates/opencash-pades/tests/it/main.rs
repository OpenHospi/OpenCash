// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Tests of the PAdES verifier against synthetic sealed PDFs.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    reason = "a fixture builder writes PDF offsets it just computed and fails loudly on a mistake"
)]

mod seal;
mod verify;
