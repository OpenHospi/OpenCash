// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::encryption;
use crate::models::{Length, Person, Vereniging};

/// Create a vereniging with the account of its first penningmeester, its first boekjaar and its
/// kostenplaats Algemeen, and invite the penningmeester by e-mail.
#[command("vereniging:create")]
async fn create_vereniging(
    /// The name of the vereniging.
    name: String,
    /// The name of the first penningmeester.
    penningmeester: String,
    /// The e-mail address of the first penningmeester.
    email: String,
    /// The first day of the first boekjaar, as the statuten set it (for example 2026-09-01).
    boekjaar_start: Date,
    /// The last day of a first boekjaar that runs from the founding and lasts longer or shorter
    /// than twelve months.
    #[arg(long)]
    first_ends_on: Option<Date>,
    /// The name in the vereniging's sign-in link `/v/<slug>`; by default its name in lower case
    /// without accents or punctuation, with a hyphen between the words (`"S.V. Café Noir"` gives
    /// `sv-cafe-noir`).
    #[arg(long)]
    slug: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let id = Vereniging::next_id().await?;
    let slug = slug.unwrap_or_else(|| name.ascii().slug());
    let length = first_ends_on.map_or(Length::TwelveMonths, |ends_on| Length::Until {
        ends_on,
        statuten_on: boekjaar_start,
    });

    encryption::create_key(id).await?;
    let founded = id
        .scope(async || {
            let penningmeester = Person {
                name: penningmeester,
                email,
            };
            Vereniging::found(
                id,
                name,
                slug,
                &penningmeester,
                boekjaar_start,
                length,
                "vereniging:create",
            )
            .await
            .map(drop)
        })
        .await;
    if let Err(error) = founded {
        // NOTE: deploy/hetzner/opencash-key-delete.hcl: the app's token never deletes a key, so the
        // person who ran this gives the one-off token that deletes the key of the id that failed.
        console.error(format!(
            "Vereniging `{id}` was not created; its key `vereniging-{id}` goes too."
        ));
        let token = console
            .password("The one-off OpenBao token that may delete this vereniging's key")
            .required(true)
            .await?;
        encryption::delete_key(id, &token).await?;
        return Err(error);
    }
    console.success(format!("Vereniging `{id}` created."));

    Ok(())
}
