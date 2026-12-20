// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A pasted list or CSV of addresses while no domain switch lets everyone in (#995, #1261): one invitation
//! without a role each, within the vereniging's daily limit, refused whole when malformed or too
//! long.

use app::mail::SendInvitation;
use app::models::{AddressList, ListError, Person, SignInDomain, User, VerenigingId};
use laravel::model::update;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::issuer_sign_in::{Idp, connect, discovery, make_generic};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const USERS: &str = "/settings/users";
const LIST: &str = "/settings/users/list";

fn people(text: &str) -> Vec<(String, String)> {
    AddressList::parse(text)
        .expect("a list")
        .people()
        .iter()
        .map(|Person { name, email }| (name.clone(), email.clone()))
        .collect()
}

fn refused_line(text: &str) -> Option<usize> {
    match AddressList::parse(text) {
        Err(ListError::Malformed { line }) => Some(line),
        _ => None,
    }
}

fn pair(name: &str, email: &str) -> (String, String) {
    (name.to_owned(), email.to_owned())
}

// NOTE: decision on #995 (owner, 2026-12-20): a bare address is named by its local part until the
// person fills in their own name.
#[test]
fn a_list_reads_bare_named_and_csv_lines() {
    assert_eq!(
        people("Piet@Example.org\n\nAnna de Vries <anna@example.org>\n  \"Bram\" <bram@example.org>  "),
        [
            pair("piet", "piet@example.org"),
            pair("Anna de Vries", "anna@example.org"),
            pair("Bram", "bram@example.org"),
        ]
    );
    // A CSV with a header, a BOM, quoted cells, semicolons and tabs.
    assert_eq!(
        people(
            "\u{feff}Voornaam;Achternaam;E-mail\r\n\"Cas\";\"Jansen\";\"cas@example.org\"\r\nDirk\tdirk@example.org\r\n"
        ),
        [pair("Cas Jansen", "cas@example.org"), pair("Dirk", "dirk@example.org")]
    );
    // Several bare addresses on one line, and each address once.
    assert_eq!(
        people("een@example.org, twee@example.org; EEN@example.org\ntwee@example.org"),
        [pair("een", "een@example.org"), pair("twee", "twee@example.org")]
    );
}

// NOTE: ASVS 5.0 2.2.1: the list is refused whole, naming the first line that fails.
#[test]
fn a_malformed_list_names_its_first_bad_line() {
    assert_eq!(refused_line("piet@example.org\ngeen adres"), Some(2));
    assert_eq!(refused_line("piet@example.org\n\nanna@"), Some(3));
    assert_eq!(refused_line("@example.org"), Some(1));
    assert_eq!(refused_line("piet@localhost"), Some(1));
    assert_eq!(refused_line("piet @example.org"), Some(1));
    assert_eq!(refused_line("piet@example.org@example.org"), Some(1));
    assert_eq!(refused_line("Piet, een@example.org, twee@example.org"), Some(1));
    assert_eq!(refused_line(&format!("{}, lang@example.org", "x".repeat(101))), Some(1));
    assert_eq!(
        refused_line(&format!("{}@example.org", "x".repeat(250))),
        Some(1),
        "an address over 254 characters"
    );
    assert!(matches!(AddressList::parse("E-mail\n\n"), Err(ListError::Empty)));
    assert!(matches!(AddressList::parse(""), Err(ListError::Empty)));
}

async fn send(app: &Application, vereniging: VerenigingId, actor: &User, addresses: &str) -> TestResponse {
    as_user(app.post(LIST).form([("addresses", addresses)]), vereniging, actor).await
}

async fn user_by_email(vereniging: VerenigingId, email: &str) -> laravel::Result<Option<User>> {
    vereniging
        .scope(async || {
            let index = User::index_of_email(vereniging, email).await?;
            User::query().filter(User::email_index.eq(index)).first().await
        })
        .await
}

#[laravel::test]
async fn a_list_sends_one_invitation_without_a_role_per_new_address(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let queue = queue::fake();
    let page = as_user(app.get(USERS), a, &pen).await;
    assert_eq!(page.assert_inertia().prop("list"), Some(&json!(true)));

    let sent = send(
        &app,
        a,
        &pen,
        "piet@example.test\nAnna <anna@example.test>\npen@example.test",
    )
    .await;
    sent.assert_redirect_to(USERS);
    let page = as_user(app.get(USERS).with_cookies_from(&sent), a, &pen).await;
    assert_eq!(
        page.assert_inertia().page().flash["invited"],
        2,
        "the penningmeester is passed over"
    );
    assert_eq!(queue.pushed::<SendInvitation>().len(), 2);
    let piet = user_by_email(a, "piet@example.test").await?.expect("Piet");
    let named = a.scope(async || piet.person().await).await?;
    assert_eq!(named.name, "piet");
    assert!(a.scope(async || piet.role().await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_malformed_list_sends_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let queue = queue::fake();

    send(&app, a, &pen, "piet@example.test\nniet-een-adres")
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("addresses", "addressLine|2")]);
    send(&app, a, &pen, "  \n")
        .await
        .assert_redirect_back()
        .assert_invalid(&["addresses"]);
    assert!(queue.pushed::<SendInvitation>().is_empty());
    assert!(user_by_email(a, "piet@example.test").await?.is_none());

    Ok(())
}

fn tight_limits() -> Application {
    app::testing::configure()
        .with_envs([
            ("INVITATION_LIMIT_PER_USER", "3"),
            ("INVITATION_LIMIT_PER_VERENIGING", "4"),
        ])
        .create()
}

// NOTE: decision on #995 (owner, 2026-12-20) and ASVS 5.0 2.4.1: only the vereniging's daily limit
// counts for a list, and a list larger than today's room is refused whole with the room.
#[laravel::test(app = tight_limits)]
async fn a_list_fits_the_vereniging_s_daily_room_or_is_refused_whole(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let queue = queue::fake();
    let five = "a1@example.test\na2@example.test\na3@example.test\na4@example.test\na5@example.test";

    send(&app, a, &pen, five)
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("addresses", "listTooLong|4")]);
    assert!(queue.pushed::<SendInvitation>().is_empty());

    // Four fit, past the penningmeester's own limit of three.
    send(
        &app,
        a,
        &pen,
        "a1@example.test\na2@example.test\na3@example.test\na4@example.test",
    )
    .await
    .assert_redirect_to(USERS);
    assert_eq!(queue.pushed::<SendInvitation>().len(), 4);
    send(&app, a, &pen, "a5@example.test")
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("addresses", "listTooLong|0")]);
    assert!(user_by_email(a, "a5@example.test").await?.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_bestuur_sends_a_list_into_its_own_vereniging(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    let (b, other) = vereniging(&app, "B").await?;
    let queue = queue::fake();

    for actor in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        send(&app, cast.id, actor, "x@example.test").await.assert_forbidden();
    }
    assert!(queue.pushed::<SendInvitation>().is_empty());
    send(&app, cast.id, &cast.bestuurslid, "x@example.test")
        .await
        .assert_redirect_to(USERS);
    // B's penningmeester invites into B only.
    send(&app, b, &other, "y@example.test").await.assert_redirect_to(USERS);
    assert!(user_by_email(cast.id, "y@example.test").await?.is_none());
    assert!(user_by_email(b, "y@example.test").await?.is_some());
    assert!(user_by_email(b, "x@example.test").await?.is_none());

    Ok(())
}

// NOTE: owner, 2026-12-20 (#1261): the list stays whenever no domain switch lets everyone at a
// domain in, whatever the issuer; with a switch on, the members come through the domain.
#[laravel::test]
async fn the_list_goes_only_where_a_domain_switch_lets_everyone_in(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let queue = queue::fake();

    let page = as_user(app.get(USERS), a, &pen).await;
    assert_eq!(page.assert_inertia().prop("list"), Some(&json!(true)));
    send(&app, a, &pen, "x@example.test").await.assert_redirect_to(USERS);
    assert_eq!(queue.pushed::<SendInvitation>().len(), 1);

    make_generic(a).await?;
    a.scope(async || {
        let mut domain = SignInDomain::add(&pen, "vereniging.example.test").await?;
        update!(domain {
            verified_at: Some(laravel::now().timestamp()),
            members_sign_in: true,
        })
        .await
        .map(drop)
    })
    .await?;

    let page = as_user(app.get(USERS), a, &pen).await;
    assert_eq!(page.assert_inertia().prop("list"), Some(&json!(false)));
    send(&app, a, &pen, "y@example.test").await.assert_not_found();
    assert_eq!(queue.pushed::<SendInvitation>().len(), 1);

    Ok(())
}
