// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Every e-mail OpenCash sends, rendered through the job that sends it, says which vereniging it is
//! about and what happened (#661).

use app::mail::{
    DeclaratieMail, DeclaratieNotice, FailedSecondFactorMail, FailedSecondFactorNotice, HardwareKeyMail,
    HardwareKeyNotice, InvitationMail, LeavingMail, LeavingNotice, LeavingWithdrawnMail, LeavingWithdrawnNotice,
    PasskeyChangedMail, PasskeyNotice, RecoveryCodeMail, ReopenedMail, ReopenedNotice, SendInvitation, SignupCodeMail,
    UnknownDeviceMail, UnknownDeviceNotice,
};
use app::mail::{DormancyMail, DormancyMailing};
use app::mail::{KeptMail, RetentionMail, RetentionMailing};
use app::models::Locale;
use app::models::{Boekjaar, Invitation, PasskeyChange, Person, Vereniging};
use laravel::mail::{self, Address};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::date;

use super::declaraties::{last, submit};
use super::verenigingen::{member, vereniging};
use super::year_end::close_ticked;

const VERENIGING: &str = "Synthetische Vereniging";
/// The sign-in link `vereniging:create` makes from [`VERENIGING`].
const MEMBER: &str = "Zeynep";
const DESCRIPTION: &str = "Boodschappen borrel";
const REASON: &str = "Late bon van de feestcommissie";

/// Asserts that the HTML and the text part of `email` hold every one of `context` and no
/// placeholder.
fn assert_carries(kind: &str, html: Option<&str>, text: Option<&str>, context: &[&str]) {
    for (part, content) in [("html", html), ("text", text)] {
        let content = content.unwrap_or_default();
        for needle in context {
            assert!(content.contains(needle), "{kind} {part} lacks {needle}: {content}");
        }
        for placeholder in [
            ":vereniging",
            ":name",
            ":amount",
            ":actor",
            ":from",
            ":hours",
            ":time",
            ":since",
            ":dormant_on",
        ] {
            assert!(
                !content.contains(placeholder),
                "{kind} {part} keeps {placeholder}: {content}"
            );
        }
    }
}

#[laravel::test]
async fn no_mail_names_the_vereniging_a_person_a_description_or_an_amount(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, VERENIGING).await?;
    let lid = a.scope(async || member(MEMBER).await).await?;
    submit(&app, a, &lid, 4321, 1).await.assert_redirect();
    let declaratie = last(a).await?;
    let queue = queue::fake();
    let (invitation, boekjaar) = a
        .scope(async || {
            Invitation::send(&pen, &lid.person().await?, None).await?;
            let invitation = Invitation::query()
                .filter(Invitation::user_id.eq(lid.id))
                .order_by(Invitation::id.desc())
                .first_or_fail()
                .await?;
            let id = Boekjaar::query().first_or_fail().await?.id;
            close_ticked(&pen, id).await?;
            Boekjaar::reopen(&pen, id, REASON).await?;
            Ok((invitation.id, id))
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
        PasskeyChange::IssuerLinked,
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

    app.job(RetentionMailing {
        vereniging: a,
        boekjaar,
        xaf_file: None,
        deleted_from: date(2035, 9, 1),
    })
    .await
    .assert_succeeded();
    app.job(DormancyMailing {
        vereniging: a,
        since: date(2027, 1, 15),
    })
    .await
    .assert_succeeded();
    app.job(LeavingNotice {
        vereniging: a,
        leaves_on: date(2027, 6, 30),
    })
    .await
    .assert_succeeded();
    app.job(LeavingWithdrawnNotice {
        vereniging: a,
        by: pen.id,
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
        ($($mail:ty => $count:expr, [$($context:expr),* $(,)?]);+ $(;)?) => {$(
            let sent = mail.sent::<$mail>();
            assert_eq!(sent.len(), $count, stringify!($mail));
            for email in &sent {
                assert_carries(stringify!($mail), email.html(), email.text(), &[$($context),*]);
            }
        )+};
    }
    let sign_in = "/sign-in".to_owned();
    check!(
        InvitationMail => 1, [VERENIGING, MEMBER, &sign_in];
        DeclaratieMail => 1, [VERENIGING, DESCRIPTION, "€ 43,21", "/declaraties/"];
        ReopenedMail => 1, [VERENIGING, "Pen", REASON, "/settings/boekjaren"];
        PasskeyChangedMail => 12, [VERENIGING, MEMBER];
        HardwareKeyMail => 2, [VERENIGING];
        UnknownDeviceMail => 1, [VERENIGING];
        FailedSecondFactorMail => 1, [VERENIGING];
        RetentionMail => 1, [VERENIGING, "2026-09-01", "2027-08-31", "2035-09-01", "/settings/export"];
        DormancyMail => 1, [VERENIGING, "2027-01-15"];
        LeavingMail => 1, [VERENIGING, "2027-06-30", "/settings/export"];
        LeavingWithdrawnMail => 1, [VERENIGING, "Pen", "/settings/export"];
    );
    assert!(
        mail.sent::<InvitationMail>()[0].subject().contains(VERENIGING),
        "the invitation's subject names the vereniging"
    );

    let deleted = a
        .scope(async || Vereniging::find_or_fail(a).await?.deletion_recipients().await)
        .await?;
    assert!(!deleted.is_empty());
    for (_, notice) in deleted {
        let email = mail::render(notice)?;
        assert!(email.subject().contains(VERENIGING), "{}", email.subject());
        assert_carries("DeletionConfirmedMail", email.html(), email.text(), &[VERENIGING]);
    }
    for locale in [Locale::Nl, Locale::En] {
        let email = mail::render(SignupCodeMail::new(locale, "482913", Timestamp::now())?)?;
        assert_carries("SignupCodeMail", email.html(), email.text(), &["482913"]);
        let email = mail::render(RecoveryCodeMail::new(locale, "482913")?)?;
        assert_carries("RecoveryCodeMail", email.html(), email.text(), &["482913"]);
        let kept = vec!["2026-0003 (D12, D13)".to_owned()];
        let email = mail::render(KeptMail::new(locale, VERENIGING, kept, date(2036, 9, 1))?)?;
        assert!(email.subject().contains(VERENIGING), "{}", email.subject());
        assert_carries(
            "KeptMail",
            email.html(),
            email.text(),
            &[VERENIGING, "2026-0003 (D12, D13)", "2036-09-01", "/settings/export"],
        );
    }

    Ok(())
}

#[test]
fn a_mail_goes_to_the_address_with_the_name() {
    let person = Person {
        name: MEMBER.to_owned(),
        email: "zeynep@example.test".to_owned(),
    };
    let address = Address::from(&person);
    assert_eq!(address.email(), "zeynep@example.test");
    assert_eq!(address.name(), Some(MEMBER));
}
