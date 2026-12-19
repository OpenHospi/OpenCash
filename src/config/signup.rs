// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// How many verenigingen may sign up, and how many codes an applicant may ask (ARCHITECTURE 4.3
/// and 4.4).
// NOTE: OWASP ASVS 5.0 2.1.3, 2.3.2 and 2.4.1 (owner, 2026-12-15): two limits on new
// administrations; ASVS 5.0 6.6.3: a limit on new codes.
#[derive(Clone, Section)]
pub struct SignupLimits {
    /// New administrations per client address in 24 hours; an IPv6 address counts as its /64.
    #[env("SIGNUP_LIMIT_PER_ADDRESS", default = 3)]
    pub per_address: u32,
    /// New administrations per day, over every client.
    #[env("SIGNUP_LIMIT_PER_DAY", default = 200)]
    pub per_day: u32,
    /// New codes per e-mail address per hour.
    #[env("SIGNUP_CODES_PER_HOUR", default = 5)]
    pub codes_per_hour: u32,
}

/// The trust anchor of the check of an uploaded KvK extract (ARCHITECTURE 4.3).
#[derive(Clone, Section)]
pub struct KvkExtractTrust {
    /// The path of a trusted list (ETSI TS 119 612) to anchor on in place of the vendored Dutch
    /// list in `docs/specs/trusted-lists/`.
    #[env("KVK_TRUSTED_LIST")]
    pub trusted_list: Option<String>,
}
