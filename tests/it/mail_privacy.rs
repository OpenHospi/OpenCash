// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Every e-mail OpenCash sends, rendered through the job that sends it, holds nothing that could
//! reveal the vereniging or a person (#608).

use app::http::handlers::language::Locale;
use app::models::{
    Boekjaar, DeclaratieMail, DeclaratieNotice, DeletionConfirmedMail, FailedSecondFactorMail,
    FailedSecondFactorNotice, HardwareKeyMail, HardwareKeyNotice, Invitation, InvitationMail, PasskeyChange,
    PasskeyChangedMail, PasskeyNotice, Person, RecoveryCodeMail, ReopenedMail, ReopenedNotice, SendInvitation,
    SignupCodeMail, UnknownDeviceMail, UnknownDeviceNotice, Vereniging,
};
use laravel::mail::{self, Address, Email};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use super::declaraties::{last, submit};
use super::verenigingen::{member, vereniging};

const VERENIGING: &str = "Synthetische Geloofsvereniging";
/// The sign-in link `vereniging:create` makes from [`VERENIGING`].
const SLUG: &str = "synthetische-geloofsvereniging";
const MEMBER: &str = "Zeynep";
const DESCRIPTION: &str = "Boodschappen borrel";
const REASON: &str = "Late bon van de feestcommissie";

/// Asserts that the subject and both parts of `email` hold none of the synthetic names, texts and
/// amounts, and not the vereniging's slug (#653).
fn assert_neutral(kind: &str, subject: &str, html: Option<&str>, text: Option<&str>) {
    let words = |part: &str| {
        part.split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "Pen" || word == MEMBER)
    };
    for (part, content) in [("subject", Some(subject)), ("html", html), ("text", text)] {
        let content = content.unwrap_or_default();
        for plaintext in [
            VERENIGING,
            SLUG,
            "/v/",
            DESCRIPTION,
            REASON,
            "43,21",
            "43.21",
            "4321",
            "Synthetisch Lid",
        ] {
            assert!(
                !content.contains(plaintext),
                "{kind} {part} holds {plaintext}: {content}"
            );
        }
        assert!(!words(content), "{kind} {part} names a person: {content}");
        assert!(
            !content.contains(":vereniging") && !content.contains(":name"),
            "{kind} {part} keeps a placeholder: {content}"
        );
    }
}

fn assert_rendered(kind: &str, email: &Email) {
    assert_neutral(kind, email.subject(), email.html(), email.text());
}

// NOTE: AVG art. 9 lid 1 and #603: at a vereniging whose membership reveals a special category,
// its name, a member's name or a declaratie read in an e-mail leave OpenCash through the relay.
#[laravel::test]
async fn no_mail_names_the_vereniging_a_person_a_description_or_an_amount(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, VERENIGING).await?;
    let slug = a.scope(async || Ok(Vereniging::find_or_fail(a).await?.slug)).await?;
    assert_eq!(slug, SLUG);
    let lid = a.scope(async || member(MEMBER).await).await?;
    submit(&app, a, &lid, 4321, 1).await.assert_redirect();
    let declaratie = last(a).await?;
    let queue = queue::fake();
    let invitation = a
        .scope(async || {
            Invitation::send(&pen, &lid.person().await?, None).await?;
            let invitation = Invitation::query()
                .filter(Invitation::user_id.eq(lid.id))
                .order_by(Invitation::id.desc())
                .first_or_fail()
                .await?;
            let id = Boekjaar::query().first_or_fail().await?.id;
            Boekjaar::close(&pen, id).await?;
            Boekjaar::reopen(&pen, id, REASON).await?;
            Ok(invitation.id)
        })
        .await?;
    let reopened = queue.pushed::<ReopenedNotice>();

    let mail = mail::fake();
    app.job(SendInvitation {
        vereniging: a,
        invitation,
    })
    .await
    .assert_succeeded();
    app.job(DeclaratieNotice {
        vereniging: a,
        declaratie: declaratie.id,
    })
    .await
    .assert_succeeded();
    app.job(ReopenedNotice { ..*reopened[0].job() })
        .await
        .assert_succeeded();
    for change in [
        PasskeyChange::Added,
        PasskeyChange::Removed,
        PasskeyChange::Recovered,
        PasskeyChange::ResetProposed,
        PasskeyChange::Reset,
    ] {
        for recipient in [lid.id, pen.id] {
            app.job(PasskeyNotice {
                vereniging: a,
                user: lid.id,
                recipient,
                change,
            })
            .await
            .assert_succeeded();
        }
    }
    for on in [true, false] {
        app.job(HardwareKeyNotice {
            vereniging: a,
            recipient: pen.id,
            on,
        })
        .await
        .assert_succeeded();
    }
    app.job(UnknownDeviceNotice {
        vereniging: a,
        user: lid.id,
        at: Timestamp::now(),
    })
    .await
    .assert_succeeded();

    app.job(FailedSecondFactorNotice {
        vereniging: a,
        user: lid.id,
        at: Timestamp::now(),
    })
    .await
    .assert_succeeded();

    macro_rules! check {
        ($($mail:ty => $count:expr),+ $(,)?) => {$(
            let sent = mail.sent::<$mail>();
            assert_eq!(sent.len(), $count, stringify!($mail));
            for email in &sent {
                assert_neutral(stringify!($mail), email.subject(), email.html(), email.text());
            }
        )+};
    }
    check!(
        InvitationMail => 1,
        DeclaratieMail => 1,
        ReopenedMail => 1,
        PasskeyChangedMail => 10,
        HardwareKeyMail => 2,
        UnknownDeviceMail => 1,
        FailedSecondFactorMail => 1,
    );

    let deleted = a
        .scope(async || Vereniging::find_or_fail(a).await?.deletion_recipients().await)
        .await?;
    assert!(!deleted.is_empty());
    for (_, notice) in deleted {
        assert_rendered("DeletionConfirmedMail", &mail::render(notice)?);
    }
    for locale in [Locale::Nl, Locale::En] {
        assert_rendered(
            "SignupCodeMail",
            &mail::render(SignupCodeMail::new(locale, "482913", Timestamp::now())?)?,
        );
        assert_rendered(
            "RecoveryCodeMail",
            &mail::render(RecoveryCodeMail::new(locale, "482913")?)?,
        );
        assert_rendered(
            "DeletionConfirmedMail",
            &mail::render(DeletionConfirmedMail::new(locale)?)?,
        );
    }

    Ok(())
}

// NOTE: #608: the relay keeps the headers too, so a mail goes to the bare address.
#[test]
fn a_mail_goes_to_the_address_without_a_name() {
    let person = Person {
        name: MEMBER.to_owned(),
        email: "zeynep@example.test".to_owned(),
    };
    let address = Address::from(&person);
    assert_eq!(address.email(), "zeynep@example.test");
    assert_eq!(address.name(), None);
}

#[test]
fn the_neutral_check_finds_a_name_a_text_and_an_amount() {
    for leaking in [
        format!("Je account bij {VERENIGING}"),
        format!("Log in via https://opencash.nl/v/{SLUG}"),
        format!("Hoi {MEMBER},"),
        format!("{DESCRIPTION} is ingediend"),
        "Bedrag: 43,21".to_owned(),
    ] {
        let caught = std::panic::catch_unwind(|| assert_neutral("test", &leaking, None, None));
        assert!(caught.is_err(), "{leaking}");
    }
    assert_neutral(
        "test",
        "Er staat iets voor je klaar in OpenCash",
        Some("OpenCash"),
        None,
    );
}
