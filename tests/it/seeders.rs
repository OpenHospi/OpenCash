// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::mail::SendInvitation;
use app::models::{Invitation, RoleKind, User, Vereniging, VerenigingId};
use app::seeders;
use laravel::db;
use laravel::queue;
use laravel::testing::prelude::*;

async fn last_vereniging() -> laravel::Result<VerenigingId> {
    Ok(db::query!("SELECT last_value FROM verenigingen_id_seq")
        .scalar::<VerenigingId>()
        .await?
        .expect("a sequence has a value"))
}

#[laravel::test]
async fn the_default_seeder_invites_a_user_of_every_role_and_a_member_without(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    app.seed(seeders::database).await;

    let mut cast = last_vereniging()
        .await?
        .scope(async || {
            let mut cast = Vec::new();
            for user in User::query().get().await? {
                assert!(user.role().await?.is_none(), "a role waits for the first passkey");
                let offered = Invitation::query()
                    .filter(Invitation::user_id.eq(user.id))
                    .first_or_fail()
                    .await?
                    .kind;
                cast.push((user.person().await?.email, offered));
            }
            Ok(cast)
        })
        .await?;
    cast.sort_by(|a, b| a.0.cmp(&b.0));

    assert_eq!(
        cast,
        [
            (
                "aspirant@example.test".to_owned(),
                Some(RoleKind::AspirantPenningmeester)
            ),
            ("bestuur@example.test".to_owned(), Some(RoleKind::Bestuur)),
            ("kascommissie@example.test".to_owned(), Some(RoleKind::Kascommissie)),
            ("lid@example.test".to_owned(), None),
            (
                "mees.van.der.langeadressen@studievereniging-proef.example.test".to_owned(),
                Some(RoleKind::Bestuur)
            ),
            ("penningmeester@example.test".to_owned(), Some(RoleKind::Penningmeester)),
        ]
    );
    assert_eq!(queue.pushed::<SendInvitation>().len(), 6);

    Ok(())
}

#[laravel::test]
async fn each_run_of_the_seeder_founds_a_vereniging_of_its_own(app: Application) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for _ in 0..2 {
        app.command_args(["db:seed"]).await.assert_successful();
        let id = last_vereniging().await?;
        ids.push(id.scope(async || Vereniging::find_or_fail(id).await).await?.id);
    }

    assert_ne!(ids[0], ids[1]);

    Ok(())
}
