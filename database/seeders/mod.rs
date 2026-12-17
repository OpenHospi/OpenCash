// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::seeder;
use laravel::time::civil::date;

use crate::models::{Grant, Invitation, Length, Person, Role, User, Vereniging};

/// Seeds a new vereniging with a user of every role and a member without one, each invited by
/// e-mail at `<role>@example.test`, so a browser journey or a local preview signs in as each.
#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    let id = Vereniging::next_id().await?;
    id.scope(async || {
        let person = |name: &str, role: &str| Person {
            name: name.to_owned(),
            email: format!("{role}@example.test"),
        };
        let penningmeester = Vereniging::found(
            id,
            "Studievereniging Proef".to_owned(),
            format!("proef-{id}"),
            &person("Sam Proef", "penningmeester"),
            date(2026, 9, 1),
            Length::TwelveMonths,
            "db:seed",
        )
        .await?;

        let mut invited = vec![penningmeester.id];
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
            if let Some(grant) = grant {
                Role::grant(&penningmeester, user.id, grant).await?;
            }
            invited.push(user.id);
        }

        // A bestuurslid with an address long enough to wrap on a phone; nobody signs in as her.
        let long = User::register(
            id,
            "Mees Lang",
            "mees.van.der.langeadressen@studievereniging-proef.example.test",
        )
        .await?;
        Role::grant(&penningmeester, long.id, Grant::Bestuur).await?;

        for user in invited {
            Invitation { vereniging: id, user }.dispatch().await?;
        }

        Ok(())
    })
    .await
}
