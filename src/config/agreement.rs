// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// Whether the signup asks to accept the verwerkersovereenkomst before its text is adopted.
#[derive(Clone, Section)]
pub struct ProcessingAgreement {
    /// Turns the acceptance on while the text is still a concept; only the tests set it. Once the
    /// text is adopted, the acceptance is on whatever this says.
    #[env("PROCESSING_AGREEMENT_REQUIRED", default = false)]
    pub required: bool,
}
