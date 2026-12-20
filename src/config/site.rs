// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;
use serde::Serialize;

/// The stichting behind OpenCash, as the footer of every public page names it. An empty value
/// leaves its part out.
// NOTE: BW 3:15d lid 1 onder a to c lists identity, address of establishment, e-mail address and
// the register number for an information society service; the footer shows those details.
// Handelsregisterwet 2007 art. 27 lid 1 onder b asks a stichting for the KvK number on its
// documents only when an onderneming belongs to it.
#[derive(Clone, Section)]
pub struct Publisher {
    #[env("OPENCASH_LEGAL_NAME")]
    pub name: Option<String>,
    #[env("OPENCASH_KVK")]
    pub kvk: Option<String>,
    /// One line, shown exactly as set.
    #[env("OPENCASH_ADDRESS")]
    pub address: Option<String>,
    #[env("OPENCASH_EMAIL")]
    pub email: Option<String>,
}

/// The footer's view of the [`Publisher`], with every empty value as `null`.
#[derive(Serialize)]
pub struct Identity<'a> {
    pub name: Option<&'a str>,
    pub kvk: Option<&'a str>,
    pub address: Option<&'a str>,
    pub email: Option<&'a str>,
}

fn set(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|value| !value.is_empty())
}

impl Publisher {
    pub fn identity(&self) -> Identity<'_> {
        Identity {
            name: set(&self.name),
            kvk: set(&self.kvk),
            address: set(&self.address),
            email: set(&self.email),
        }
    }
}
