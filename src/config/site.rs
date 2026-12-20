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

/// The public site's own URL, apart from the vereniging's app on `APP_URL` (owner, 2026-12-20,
/// #1243).
#[derive(Clone, Section)]
pub struct Site {
    /// Such as `https://opencash.nl`. Unset, a local server serves the site and the app on
    /// `APP_URL`; every other server refuses to start without it.
    #[env("SITE_URL")]
    pub url: Option<String>,
}

/// The hosts of the site and the app, when each has its own.
#[derive(Clone, Debug)]
pub struct Hosts {
    pub site: String,
    pub app: String,
}

impl Site {
    /// The site's URL without a trailing slash, when it is set.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        set(&self.url).map(|url| url.trim_end_matches('/'))
    }

    /// The site's and the app's hosts, when `SITE_URL` names a host other than `app_url`'s.
    #[must_use]
    pub fn hosts(&self, app_url: &str) -> Option<Hosts> {
        let site = host(self.url()?)?;
        let app = host(app_url)?;
        (site != app).then_some(Hosts { site, app })
    }

    /// The links a page on `host` makes to the site and to the app: empty for its own host, the
    /// other host's URL otherwise.
    #[must_use]
    pub fn links(&self, app_url: &str, host: &str) -> Links {
        let app_url = app_url.trim_end_matches('/');
        let prefix = |url: &str| {
            if self::host(url).is_some_and(|own| own.eq_ignore_ascii_case(host)) {
                String::new()
            } else {
                url.to_owned()
            }
        };
        match self.url() {
            Some(site) if self.hosts(app_url).is_some() => Links {
                site: prefix(site),
                app: prefix(app_url),
            },
            _ => Links::default(),
        }
    }
}

/// Where a page's links to the site and to the app start.
#[derive(Default, Serialize)]
pub struct Links {
    pub site: String,
    pub app: String,
}

/// The host of `url`, when it parses.
fn host(url: &str) -> Option<String> {
    url::Url::parse(url).ok()?.host_str().map(str::to_ascii_lowercase)
}
