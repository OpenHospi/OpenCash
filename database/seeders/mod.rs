// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::seeder;
use laravel::time::civil::date;

use crate::encryption;
use crate::models::{Grant, Invitation, Length, Offer, Person, User, Vereniging};

/// Seeds a new vereniging with an invitation into every role and one without, each by e-mail at
/// `<role>@example.test`, so a browser journey or a local preview signs in as each; the role
/// follows the first passkey.
#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    let id = Vereniging::next_id().await?;
    encryption::create_key(id).await?;
    id.scope(async || {
        let person = |name: &str, role: &str| Person {
            name: name.to_owned(),
            email: format!("{role}@example.test"),
        };
        Vereniging::found(
            id,
            "Studievereniging Proef".to_owned(),
            format!("proef-{id}"),
            &person("Sam Proef", "penningmeester"),
            date(2026, 9, 1),
            Length::TwelveMonths,
            "db:seed",
        )
        .await?;

        for (name, role, grant) in [
            ("Bo Bestuur", "bestuur", Some(Grant::Bestuur)),
            (
                "Kim Kascommissie",
                "kascommissie",
                Some(Grant::Kascommissie {
                    appointed_on: date(2026, 10, 1),
                }),
            ),
            ("Ari Aspirant", "aspirant", Some(Grant::AspirantPenningmeester)),
            ("Lou Lid", "lid", None),
        ] {
            let Person { name, email } = person(name, role);
            let user = User::register(id, &name, &email).await?;
            Invitation::from_console(&user, grant.map_or(Offer::Member, Offer::Role), "db:seed").await?;
        }

        // A bestuurslid with an address long enough to wrap on a phone; nobody signs in as her.
        let long = User::register(
            id,
            "Mees Lang",
            "mees.van.der.langeadressen@studievereniging-proef.example.test",
        )
        .await?;
        Invitation::from_console(&long, Offer::Role(Grant::Bestuur), "db:seed").await?;

        Ok(())
    })
    .await
}
