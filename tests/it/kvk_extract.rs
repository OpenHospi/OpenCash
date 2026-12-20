// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The upload of a signed KvK extract by a bestuurslid of a pending vereniging, against a
//! synthetic PKI: a test CA for seals with a fake "Kamer van Koophandel" seal, a fake
//! time-stamping authority and the trusted list that names both.

use std::sync::OnceLock;

use app::config::database::ADMIN_CONNECTION;
use app::config::services::OpenBao;
use app::kvk::extract::{Outcome, legal_form};
use app::mail::TeamKvkExtractMail;
use app::models::{AuditAction, AuditRecord, Document, KvkExtract, Vereniging, VerenigingId, VerenigingStatus};
use jiff::civil::date;
use jiff::{SignedDuration, Timestamp};
use laravel::db;
use laravel::http::client::{self, Attachment, Request};
use laravel::mail;
use laravel::model::update;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::database::with_own_database;
use crate::roles::{Cast, as_user};
use crate::seal::{CA_CRL_URL, LOOPBACK_CRL_URL, STAMPS_CRL_URL, Seal, Sealer, Unit, pki};
use crate::signup::{found, founded, kvk_answers, signed_up};

const HOME: &str = "/home";
const UPLOAD: &str = "/kvk-uittreksel";

/// The app with the synthetic trusted list as its trust anchor.
pub(crate) fn app_with_a_test_anchor() -> Application {
    app::testing::configure()
        .with_envs([("KVK_TRUSTED_LIST", test_anchor())])
        .create()
}

/// The text of a synthetic extract of `rechtsvorm` for `number`, with "Pen Voorbeeld" as bestuurder.
fn lines(number: &str, rechtsvorm: &str) -> Vec<String> {
    [
        "Business Register extract",
        "CCI number",
        number,
        "Legal entity",
        "Legal form",
        rechtsvorm,
        "Studievereniging Voorbeeld",
        "Corporate seat",
        "Utrecht",
        "Board member",
        "Name",
        "Voorbeeld, Pen",
    ]
    .iter()
    .map(|line| (*line).to_owned())
    .collect()
}

/// A passing extract of a vereniging with KvK number `number` whose one bestuurder is "Ander, Iemand".
pub(crate) fn extract_of_another_bestuurder(number: &str) -> Seal {
    let mut seal = extract(number);
    let last = seal.lines.last_mut().expect("a bestuurder line");
    "Ander, Iemand".clone_into(last);
    seal
}

/// A passing extract of a vereniging with KvK number `number`.
pub(crate) fn extract(number: &str) -> Seal {
    Seal {
        lines: lines(
            number,
            "Vereniging met volledige rechtsbevoegdheid (comparable with an association)",
        ),
        ..Seal::new(&[])
    }
}

/// Makes the cast's vereniging a pending signup with the KvK number `number`.
async fn pending(cast: &Cast, number: &str) -> laravel::Result<()> {
    cast.id
        .scope(async || {
            let mut row = Vereniging::find_or_fail(cast.id).await?;
            update!(row {
                status: VerenigingStatus::Pending,
                kvk_number: Some(number.to_owned()),
            })
            .await
            .map(drop)
        })
        .await
}

/// Lets OpenBao through and fakes nothing else, so a CRL fetch never leaves the test.
pub(crate) fn network() -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake().allow_stray_requests([format!("{openbao}/*")])
}

async fn upload(app: &Application, cast: &Cast, user: &app::models::User, pdf: Vec<u8>) -> TestResponse {
    as_user(
        app.post(UPLOAD)
            .attach("file", Attachment::from_data(pdf, "uittreksel.pdf")),
        cast.id,
        user,
    )
    .await
}

async fn stored(vereniging: VerenigingId) -> laravel::Result<Option<KvkExtract>> {
    vereniging.scope(async || KvkExtract::of(vereniging).await).await
}

async fn outcome_of(app: &Application, cast: &Cast, seal: &Seal) -> laravel::Result<Outcome> {
    upload(app, cast, &cast.pen, seal.pdf()).await.assert_redirect_to(HOME);
    Ok(stored(cast.id).await?.expect("a checked extract").outcome)
}

// NOTE: docs/ARCHITECTURE.md 4.3 (owner, 2026-12-18): a verified extract of a vereniging moves the
// application up the queue; only the listed result fields are kept.
#[laravel::test(app = app_with_a_test_anchor)]
async fn a_valid_extract_passes_and_moves_the_application_up(app: Application) -> laravel::Result<()> {
    let _http = network();
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000013").await?;
    let pdf = extract("90000013").pdf();

    let back = upload(&app, &cast, &cast.pen, pdf.clone()).await;
    back.assert_redirect_to(HOME);
    let shown = as_user(app.get(HOME).with_cookies_from(&back), cast.id, &cast.pen).await;
    assert_eq!(shown.assert_inertia().page().flash["kvkExtract"], "passed");

    let kept = stored(cast.id).await?.expect("a checked extract");
    assert_eq!(kept.outcome, Outcome::Passed);
    assert_eq!(kept.kvk_number.as_deref(), Some("90000013"));
    assert_eq!(kept.name.as_deref(), Some("Studievereniging Voorbeeld"));
    assert_eq!(
        kept.rechtsvorm.as_deref(),
        Some("Vereniging met volledige rechtsbevoegdheid")
    );
    assert_eq!(kept.uploader_is_bestuurder, Some(true));
    assert_eq!(kept.uploaded_by, cast.pen.id);
    assert!(kept.signed_at.is_some() && kept.signer_serial.is_some() && kept.signer_issuer.is_some());
    assert_eq!(kept.sha256.len(), 64);
    let audits = cast
        .id
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::KvkExtractChecked))
                .count()
                .await
        })
        .await?;
    assert_eq!(audits, 1);

    // The card and the banner action are gone once the check passed.
    let page = as_user(app.get(HOME), cast.id, &cast.pen).await;
    let inertia = page.assert_ok().assert_inertia();
    assert_eq!(inertia.prop("kvkUittreksel"), Some(&Value::Null));
    assert_eq!(inertia.prop("shell.banner.extract"), Some(&Value::Bool(false)));
    upload(&app, &cast, &cast.pen, pdf).await.assert_forbidden();

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: the PDF is verified in memory and never stored.
#[laravel::test(app = app_with_a_test_anchor)]
async fn no_file_of_the_extract_remains(app: Application) -> laravel::Result<()> {
    let _http = network();
    let disk = storage::fake("local")?;
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000015").await?;

    upload(&app, &cast, &cast.pen, extract("90000015").pdf())
        .await
        .assert_redirect_to(HOME);

    let files: Vec<String> = disk.all_files("").try_collect().await?;
    assert!(files.is_empty(), "{files:?}");
    let documents = cast.id.scope(async || Document::query().count().await).await?;
    assert_eq!(documents, 0);

    Ok(())
}

#[laravel::test(app = app_with_a_test_anchor)]
async fn every_refusal_keeps_the_application_pending_with_its_reason(app: Application) -> laravel::Result<()> {
    let _http = network();
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000016").await?;
    let mut altered = extract("90000016").pdf();
    let at = altered
        .windows(9)
        .position(|window| window == b"Corporate")
        .expect("the text");
    altered[at] = b'c';
    let cases = [
        (
            Seal {
                sealer: Sealer::OtherOrganisation,
                ..extract("90000016")
            },
            Outcome::WrongSigner,
        ),
        (
            Seal {
                sealer: Sealer::Untrusted,
                ..extract("90000016")
            },
            Outcome::Untrusted,
        ),
        (
            Seal {
                sealer: Sealer::Revoked,
                ..extract("90000016")
            },
            Outcome::Revoked,
        ),
        (
            Seal {
                at: Timestamp::now() - SignedDuration::from_hours(24 * 100),
                ..extract("90000016")
            },
            Outcome::TooOld,
        ),
        (
            Seal {
                lines: lines("90000016", "Besloten Vennootschap"),
                ..extract("90000016")
            },
            Outcome::OtherLegalForm,
        ),
        (
            Seal {
                lines: lines("90000016", "Vereniging van eigenaars"),
                ..extract("90000016")
            },
            Outcome::OtherLegalForm,
        ),
        (
            Seal {
                lines: lines("90000016", "Iets anders"),
                ..extract("90000016")
            },
            Outcome::UnknownLegalForm,
        ),
        (
            Seal {
                lines: lines("90000003", "Vereniging met volledige rechtsbevoegdheid"),
                ..extract("90000016")
            },
            Outcome::OtherKvkNumber,
        ),
        (
            Seal {
                lines: vec!["Some text".to_owned()],
                ..extract("90000016")
            },
            Outcome::Unreadable,
        ),
    ];
    // A minute apart, so the limit of three uploads a minute never refuses one.
    for (seal, outcome) in &cases {
        app.travel(1.minutes());
        assert_eq!(outcome_of(&app, &cast, seal).await?, *outcome, "{outcome:?}");
    }
    app.travel(1.minutes());
    upload(&app, &cast, &cast.pen, altered).await.assert_redirect_to(HOME);
    assert_eq!(stored(cast.id).await?.expect("a check").outcome, Outcome::Altered);

    let vereniging = cast.id.scope(async || Vereniging::find_or_fail(cast.id).await).await?;
    assert_eq!(vereniging.status, VerenigingStatus::Pending);
    let page = as_user(app.get(HOME), cast.id, &cast.pen).await;
    page.assert_ok()
        .assert_inertia()
        .equals("kvkUittreksel.outcome", "altered");

    Ok(())
}

#[laravel::test(app = app_with_a_test_anchor)]
async fn a_file_that_is_no_pdf_is_refused_before_the_check(app: Application) -> laravel::Result<()> {
    let _http = network();
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000017").await?;

    as_user(
        app.post(UPLOAD)
            .attach("file", Attachment::from_data(b"no pdf".to_vec(), "uittreksel.pdf")),
        cast.id,
        &cast.pen,
    )
    .await
    .assert_invalid_messages(&[("file", "kvkExtractKind")]);

    assert!(stored(cast.id).await?.is_none());

    Ok(())
}

// NOTE: RFC 5280 4.2.1.13: a CRL the document lacks is fetched from the address in the
// certificate, with a timeout; an outage is its own outcome, never a pass.
#[laravel::test(app = app_with_a_test_anchor)]
async fn a_missing_crl_is_fetched_and_an_outage_shows(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000019").await?;
    let seal = Seal {
        dss: false,
        ..extract("90000019")
    };
    {
        let _http = network()
            .with(STAMPS_CRL_URL, client::response().body(pki().stamps_crl()))
            .with(CA_CRL_URL, client::failed_connection());
        assert_eq!(outcome_of(&app, &cast, &seal).await?, Outcome::RevocationUnavailable);
    }
    let http = network()
        .with(STAMPS_CRL_URL, client::response().body(pki().stamps_crl()))
        .with(CA_CRL_URL, client::response().body(pki().seals_crl()));

    assert_eq!(outcome_of(&app, &cast, &seal).await?, Outcome::Passed);
    http.assert_sent(|request: &Request| request.url() == CA_CRL_URL);

    Ok(())
}

// NOTE: OWASP ASVS 5.0 1.3.6: a CRL address from the upload is fetched only over http or https
// on its default port at a host name, so a loopback address is never asked.
#[laravel::test(app = app_with_a_test_anchor)]
async fn a_crl_address_at_the_loopback_address_is_never_fetched(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000035").await?;
    let seal = Seal {
        dss: false,
        unit: Unit::Loopback,
        ..extract("90000035")
    };
    let http = network().with(CA_CRL_URL, client::response().body(pki().seals_crl()));

    assert_eq!(outcome_of(&app, &cast, &seal).await?, Outcome::RevocationUnavailable);
    http.assert_sent(|request: &Request| request.url() == CA_CRL_URL);
    assert!(
        http.sent().iter().all(|request| request.url() != LOOPBACK_CRL_URL),
        "the loopback CRL was asked"
    );

    Ok(())
}

// NOTE: OWASP ASVS 5.0 2.4.1: each upload is a PDF check and may fetch CRLs, so a user uploads at
// most three a minute; another user keeps their own limit.
#[laravel::test(app = app_with_a_test_anchor)]
async fn the_fourth_upload_of_a_user_in_a_minute_is_refused(app: Application) -> laravel::Result<()> {
    let _http = network();
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000043").await?;
    // A refused extract, so the ask stays open and the policy lets each upload through.
    let pdf = Seal {
        lines: vec!["Some text".to_owned()],
        ..extract("90000043")
    }
    .pdf();

    for _ in 0..3 {
        upload(&app, &cast, &cast.pen, pdf.clone())
            .await
            .assert_redirect_to(HOME);
    }
    upload(&app, &cast, &cast.pen, pdf.clone()).await.assert_status(429);
    upload(&app, &cast, &cast.bestuurslid, pdf.clone())
        .await
        .assert_redirect_to(HOME);
    app.travel(1.minutes());
    upload(&app, &cast, &cast.pen, pdf).await.assert_redirect_to(HOME);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: any bestuurslid or the penningmeester uploads; no other role
// and no other vereniging.
#[laravel::test(app = app_with_a_test_anchor)]
async fn only_a_bestuurslid_of_the_pending_vereniging_uploads(app: Application) -> laravel::Result<()> {
    let _http = network();
    let cast = Cast::new(&app, "A").await?;
    let other = Cast::new(&app, "B").await?;
    pending(&cast, "90000021").await?;
    pending(&other, "90000099").await?;

    for user in [&cast.kascommissie, &cast.aspirant, &cast.lid] {
        upload(&app, &cast, user, extract("90000021").pdf())
            .await
            .assert_forbidden();
        let page = as_user(app.get(HOME), cast.id, user).await;
        assert_eq!(page.assert_inertia().prop("kvkUittreksel"), Some(&Value::Null));
    }
    // A bestuurslid of B signed in to A reaches nothing of A.
    upload(&app, &cast, &other.bestuurslid, extract("90000021").pdf())
        .await
        .assert_forbidden();
    assert!(stored(cast.id).await?.is_none());

    upload(&app, &cast, &cast.bestuurslid, extract("90000021").pdf())
        .await
        .assert_redirect_to(HOME);
    let kept = stored(cast.id).await?.expect("a check");
    assert_eq!(kept.uploaded_by, cast.bestuurslid.id);
    assert_eq!(kept.uploader_is_bestuurder, Some(false));
    // The extract passed but names another bestuurder, so the card asks a named one to upload it.
    let page = as_user(app.get(HOME), cast.id, &cast.bestuurslid).await;
    page.assert_ok()
        .assert_inertia()
        .equals("kvkUittreksel.outcome", "not_bestuurder");
    assert!(stored(other.id).await?.is_none());

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3: skipping the upload leaves the signup as it was; an approved
// vereniging and one without a KvK number never see the ask.
#[laravel::test(app = app_with_a_test_anchor)]
async fn the_ask_shows_only_while_it_can_help(app: Application) -> laravel::Result<()> {
    let _http = network();
    let cast = Cast::new(&app, "A").await?;

    let page = as_user(app.get(HOME), cast.id, &cast.pen).await;
    assert_eq!(page.assert_inertia().prop("kvkUittreksel"), Some(&Value::Null));
    upload(&app, &cast, &cast.pen, extract("90000023").pdf())
        .await
        .assert_forbidden();

    pending(&cast, "90000023").await?;
    let page = as_user(app.get(HOME), cast.id, &cast.pen).await;
    let inertia = page.assert_ok().assert_inertia();
    inertia.equals("kvkUittreksel.outcome", Value::Null);
    inertia.equals("shell.banner.extract", true);

    cast.id
        .scope(async || {
            let mut row = Vereniging::find_or_fail(cast.id).await?;
            update!(row { kvk_number: None }).await.map(drop)
        })
        .await?;
    let page = as_user(app.get(HOME), cast.id, &cast.pen).await;
    assert_eq!(page.assert_inertia().prop("kvkUittreksel"), Some(&Value::Null));

    Ok(())
}

/// The path of the synthetic trusted list, written once per run.
pub(crate) fn test_anchor() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let path = std::env::temp_dir().join(format!("opencash-test-trusted-list-{}.xml", std::process::id()));
        std::fs::write(&path, pki().trusted_list()).expect("the trusted list is written");
        path.to_string_lossy().into_owned()
    })
}

// NOTE: docs/ARCHITECTURE.md 4.1 and 4.3: the admin user reads the outcome and the fast lane through
// its view, metadata only.
#[laravel::test]
async fn the_review_queue_reads_the_outcome_and_puts_a_pass_first(app: Application) -> laravel::Result<()> {
    with_own_database(
        &app,
        "kvk_extract",
        4,
        &[("KVK_TRUSTED_LIST", test_anchor())],
        async |app| {
            let _http = network();
            let cast = Cast::new(app, "A").await?;
            pending(&cast, "90000025").await?;
            let review = async || {
                db::using_connection(ADMIN_CONNECTION, async {
                    db::query!(
                        "SELECT coalesce(fast_lane::text, '-') || ' ' || coalesce(kvk_extract, '-')
                     FROM admin_verenigingen WHERE id = {cast.id}"
                    )
                    .scalar::<String>()
                    .await
                })
                .await
            };
            assert_eq!(review().await?.as_deref(), Some("- -"));

            upload(
                app,
                &cast,
                &cast.pen,
                Seal {
                    lines: lines("90000025", "Iets anders"),
                    ..extract("90000025")
                }
                .pdf(),
            )
            .await
            .assert_redirect_to(HOME);
            assert_eq!(review().await?.as_deref(), Some("- unknown_legal_form"));

            // NOTE: owner, 2026-12-18 (#726): a vereniging van eigenaars takes no fast lane.
            upload(
                app,
                &cast,
                &cast.pen,
                Seal {
                    lines: lines("90000025", "Vereniging van Eigenaars"),
                    ..extract("90000025")
                }
                .pdf(),
            )
            .await
            .assert_redirect_to(HOME);
            assert_eq!(review().await?.as_deref(), Some("- other_legal_form"));

            upload(app, &cast, &cast.pen, extract_of_another_bestuurder("90000025").pdf())
                .await
                .assert_redirect_to(HOME);
            assert_eq!(review().await?.as_deref(), Some("- passed"));

            // The fourth upload waits out the limit of three a minute.
            app.travel(1.minutes());
            upload(app, &cast, &cast.pen, extract("90000025").pdf())
                .await
                .assert_redirect_to(HOME);
            assert_eq!(review().await?.as_deref(), Some("true passed"));

            Ok(())
        },
    )
    .await
}

// NOTE: Handelsregisterbesluit 2008 art. 28 and 30: the verenigingen pass; the coöperatie, the
// OWM and the vereniging van eigenaars (owner, 2026-12-18, #726) do not; the rest is unknown.
#[test]
fn sorts_the_rechtsvormen_of_the_handelsregister() {
    for (rechtsvorm, outcome) in [
        ("Vereniging met volledige rechtsbevoegdheid", Outcome::Passed),
        ("vereniging met beperkte rechtsbevoegdheid", Outcome::Passed),
        ("Vereniging zonder volledige rechtsbevoegdheid", Outcome::Passed),
        ("Coöperatie", Outcome::OtherLegalForm),
        ("Coöperatie U.A.", Outcome::OtherLegalForm),
        ("Onderlinge Waarborgmaatschappij", Outcome::OtherLegalForm),
        ("Vereniging van Eigenaars", Outcome::OtherLegalForm),
        ("Besloten Vennootschap", Outcome::OtherLegalForm),
        ("Stichting", Outcome::OtherLegalForm),
        ("Vereniging", Outcome::UnknownLegalForm),
        ("Kerkelijke gemeente", Outcome::UnknownLegalForm),
    ] {
        assert_eq!(legal_form(rechtsvorm), outcome, "{rechtsvorm}");
    }
}

/// The app with the synthetic trusted list and the team's address that hears of a passed extract.
fn notifying() -> Application {
    app::testing::configure()
        .with_envs([
            ("KVK_TRUSTED_LIST", test_anchor()),
            ("ADMIN_NOTIFY_ADDRESS", "team@example.test"),
        ])
        .create()
}

// NOTE: #726 (owner, 2026-12-18): a passed extract moves the application up, so the team hears of
// it, with the metadata of the admin dashboard only; a refusal sends nothing.
#[laravel::test(app = notifying)]
async fn a_passed_extract_mails_the_team_its_metadata_only(app: Application) -> laravel::Result<()> {
    let _kvk = kvk_answers(found());
    let signed_in = signed_up(&app, "Synthetica <b>", "pen@example.test", [203, 0, 113, 40]).await;
    signed_in.assert_redirect_to("/recovery-codes");
    let (vereniging, _) = founded(&signed_in).await?;
    let kvk = vereniging.kvk_number.clone().expect("a KvK number");
    let mail = mail::fake();
    // A minute apart, so the limit of three uploads a minute never refuses one.
    let send = async |seal: Seal| {
        app.travel(1.minutes());
        app.post(UPLOAD)
            .attach("file", Attachment::from_data(seal.pdf(), "uittreksel.pdf"))
            .with_cookies_from(&signed_in)
            .await
            .assert_redirect_to(HOME);
    };

    for rechtsvorm in ["Stichting", "Vereniging van eigenaars"] {
        send(Seal {
            lines: lines(&kvk, rechtsvorm),
            ..extract(&kvk)
        })
        .await;
        mail.assert_not_sent::<TeamKvkExtractMail>();
    }
    assert_eq!(
        stored(vereniging.id).await?.map(|kept| kept.outcome),
        Some(Outcome::OtherLegalForm)
    );

    // NOTE: docs/ARCHITECTURE.md 4.3: only an extract that names its uploader moves the signup up.
    send(extract_of_another_bestuurder(&kvk)).await;
    mail.assert_not_sent::<TeamKvkExtractMail>();

    send(extract(&kvk)).await;
    mail.assert_sent_times::<TeamKvkExtractMail>(1);
    let sent = mail.sent::<TeamKvkExtractMail>();
    let email = &sent[0];
    assert!(email.has_to("team@example.test"));
    assert_eq!(email.subject(), "KvK-uittreksel gecontroleerd: Synthetica <b>");
    let link = format!("http://localhost/admin/verenigingen/{}", vereniging.id);
    let html = email.html().unwrap_or_default();
    assert!(
        html.contains("Synthetica &lt;b&gt;") && !html.contains("Synthetica <b>"),
        "{html}"
    );
    for part in [html, email.text().unwrap_or_default()] {
        for needle in ["Utrecht", link.as_str()] {
            assert!(part.contains(needle), "lacks {needle}: {part}");
        }
        for personal in [
            "pen@",
            "example.test",
            "Voorbeeld, Pen",
            "Studievereniging Voorbeeld",
            kvk.as_str(),
        ] {
            assert!(!part.contains(personal), "holds {personal}: {part}");
        }
    }

    Ok(())
}

// NOTE: #726 (owner, 2026-12-18): an extract is at most 90 days old, counted in Amsterdam calendar
// days, so a seal of late on 19 September summer time is 90 days old on 18 December winter time.
#[laravel::test(app = app_with_a_test_anchor)]
async fn an_extract_of_90_days_passes_and_one_of_91_does_not(app: Application) -> laravel::Result<()> {
    let _http = network();
    let cast = Cast::new(&app, "A").await?;
    pending(&cast, "90000027").await?;
    app.travel_to(date(2026, 12, 18).at(23, 30, 0, 0).in_tz("Europe/Amsterdam")?);
    let sealed_at = |day: i8, hour: i8, minute: i8| -> laravel::Result<Timestamp> {
        Ok(date(2026, 9, day)
            .at(hour, minute, 0, 0)
            .in_tz("Europe/Amsterdam")?
            .timestamp())
    };

    for (at, outcome) in [
        (sealed_at(18, 23, 50)?, Outcome::TooOld),
        (sealed_at(19, 0, 10)?, Outcome::Passed),
    ] {
        let seal = Seal {
            at,
            ..extract("90000027")
        };
        assert_eq!(outcome_of(&app, &cast, &seal).await?, outcome, "{at}");
    }

    Ok(())
}

// NOTE: decision on #1205 (owner, 2026-12-20): a passing signed extract of the number a vereniging
// asks for later moves its request up the team's queue, as at signup.
#[laravel::test]
async fn an_extract_of_the_number_asked_for_later_moves_the_request_up(app: Application) -> laravel::Result<()> {
    with_own_database(
        &app,
        "kvk_extract_request",
        4,
        &[("KVK_TRUSTED_LIST", test_anchor())],
        async |app| {
            let _http = kvk_answers(found());
            let cast = Cast::new(app, "A").await?;
            upload(app, &cast, &cast.pen, extract("90000001").pdf())
                .await
                .assert_forbidden();

            let looked_up = as_user(
                app.post("/settings/vereniging/kvk-nummer")
                    .json(serde_json::json!({ "kvk": "90000001" })),
                cast.id,
                &cast.pen,
            )
            .await;
            let kept = looked_up
                .session("kvk_number_lookup")
                .cloned()
                .expect("a looked-up number");
            as_user(
                app.post("/settings/vereniging/kvk-nummer/aanvraag")
                    .with_session(serde_json::json!({ "kvk_number_lookup": kept })),
                cast.id,
                &cast.pen,
            )
            .await
            .assert_redirect();
            let page = as_user(app.get(HOME), cast.id, &cast.pen).await;
            page.assert_inertia().equals("kvkUittreksel.outcome", Value::Null);
            let review = async || {
                db::using_connection(ADMIN_CONNECTION, async {
                    db::query!(
                        "SELECT fast_lane::text || ' ' || coalesce(kvk_extract, '-') FROM admin_kvk_number_requests"
                    )
                    .scalar::<String>()
                    .await
                })
                .await
            };
            assert_eq!(review().await?.as_deref(), Some("false -"));

            upload(app, &cast, &cast.pen, extract("90000002").pdf())
                .await
                .assert_redirect_to(HOME);
            assert_eq!(review().await?.as_deref(), Some("false other_kvk_number"));
            upload(app, &cast, &cast.pen, extract("90000001").pdf())
                .await
                .assert_redirect_to(HOME);
            assert_eq!(review().await?.as_deref(), Some("true passed"));
            let page = as_user(app.get(HOME), cast.id, &cast.pen).await;
            assert_eq!(page.assert_inertia().prop("kvkUittreksel"), Some(&Value::Null));

            Ok(())
        },
    )
    .await
}
