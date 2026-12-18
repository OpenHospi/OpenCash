// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::config::Section;

/// The platform admin dashboard: where it is served and its sign-in through OpenHospi's own Google
/// Workspace (`docs/ARCHITECTURE.md` 4.1 and 4.4).
#[derive(Clone, Section)]
pub struct AdminDashboard {
    /// The dashboard's own host, such as `admin.opencash.nl`, where its pages sit at the root.
    /// Unset, a local server shows them under `/admin` of the app's host, because Google accepts
    /// plain `http` redirects for `localhost` only; every other server refuses to start without it.
    #[env("ADMIN_HOST")]
    pub host: Option<String>,
    /// The OAuth client of the Google Cloud project `opencash-admin`.
    #[env("ADMIN_GOOGLE_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("ADMIN_GOOGLE_CLIENT_SECRET")]
    pub client_secret: Option<String>,
    /// The Workspace's primary domain, the `hd` claim of every admin account's ID token.
    #[env("ADMIN_GOOGLE_HD")]
    pub hd: Option<String>,
    /// The address of the group whose direct members get the support role.
    #[env("ADMIN_GROUP_SUPPORT")]
    pub support_group: Option<String>,
    /// The address of the group whose direct members get the bestuur role.
    #[env("ADMIN_GROUP_BESTUUR")]
    pub bestuur_group: Option<String>,
    /// The team's address that hears of every new signup, such as `ops@opencash.nl`. Unset, no
    /// such mail goes out; production refuses to start without it.
    #[env("ADMIN_NOTIFY_ADDRESS")]
    pub notify_address: Option<String>,
}

/// The admin sign-in through Google Workspace, when every one of its settings is set.
#[derive(Clone, Copy, Debug)]
pub struct Workspace<'a> {
    pub client_id: &'a str,
    pub client_secret: &'a str,
    pub hd: &'a str,
    pub support_group: &'a str,
    pub bestuur_group: &'a str,
}

impl AdminDashboard {
    /// The Google Workspace sign-in; `None`, and admin sign-in is off, unless all five settings are
    /// set.
    #[must_use]
    pub fn workspace(&self) -> Option<Workspace<'_>> {
        Some(Workspace {
            client_id: set(&self.client_id)?,
            client_secret: set(&self.client_secret)?,
            hd: set(&self.hd)?,
            support_group: set(&self.support_group)?,
            bestuur_group: set(&self.bestuur_group)?,
        })
    }

    /// The dashboard's own host, when it has one.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref().filter(|host| !host.is_empty())
    }

    /// The team's address for new signups, when it is set.
    #[must_use]
    pub fn notify_address(&self) -> Option<&str> {
        set(&self.notify_address)
    }

    /// Where the dashboard's pages start: the root of its own host, or `/admin` on a local server.
    #[must_use]
    pub fn base(&self) -> &'static str {
        if self.host().is_some() { "" } else { "/admin" }
    }
}

/// A setting's value, when it is set and not empty.
fn set(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}
