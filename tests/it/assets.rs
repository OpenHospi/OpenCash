// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::fs;

use app::http::middleware::SignedIn;
use app::models::asset::schedule::{Herzien, Kept, Straight, herzien, retention};
use app::models::{
    Account, AccountId, Asset, AssetKind, AuditAction, AuditRecord, Boekjaar, Grant, JournalEntry, JournalLine,
    Kostenplaats, NewAccount, NewEntry, User, VerenigingId,
};
use app::rules::Herziening;
use app::rules::herziening::SOURCES;
use aws_lc_rs::digest::{SHA256, digest};
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};
use opencash_money::Side;
use serde_json::{Value, json};

use super::database::check_now;
use super::journal::{SOURCE, account, line};
use super::verenigingen::{give_role, member, vereniging};

pub(crate) fn session(vereniging: VerenigingId) -> Value {
    let now = laravel::now().timestamp();
    json!({ "signed_in": SignedIn { vereniging, at: now, seen: now } })
}

fn straight(depreciable: i64, before: i64, in_use_on: Date, booked_on: Date, years: i16) -> Straight {
    Straight::new(depreciable, before, in_use_on, booked_on, years).unwrap()
}

// NOTE: BW 2:386 lid 4: straight-line over the expected life. The month of ingebruikname counts in
// full and the running total rounds half up, so the years add up to the depreciable amount exactly.
#[test]
fn straight_line_rounds_the_running_total_and_adds_up_to_the_whole() {
    let asset = straight(100_000, 0, date(2026, 10, 5), date(2026, 10, 5), 3);
    let first = asset.accumulated(date(2027, 8, 31)).unwrap();
    let second = asset.accumulated(date(2028, 8, 31)).unwrap();
    let third = asset.accumulated(date(2029, 8, 31)).unwrap();
    let last = asset.accumulated(date(2029, 9, 30)).unwrap();
    // Eleven months of 36: 30 555.56 rounds up; 23 months: 63 888.89.
    assert_eq!((first, second - first, third - second), (30_556, 33_333, 33_333));
    assert_eq!(last, 100_000);
    assert_eq!(asset.accumulated(date(2040, 1, 1)).unwrap(), 100_000);
    assert_eq!(asset.accumulated(date(2026, 9, 30)).unwrap(), 0);
}

#[test]
fn half_a_cent_rounds_up_and_less_rounds_down() {
    // 6 cents over 12 months: half a cent after the first month, a cent and a half after the third.
    let asset = straight(6, 0, date(2026, 1, 1), date(2026, 1, 1), 1);
    assert_eq!(asset.accumulated(date(2026, 1, 31)).unwrap(), 1);
    assert_eq!(asset.accumulated(date(2026, 3, 1)).unwrap(), 2);
    // 5 cents over 12 months: 0.42 after one month rounds down.
    let asset = straight(5, 0, date(2026, 1, 1), date(2026, 1, 1), 1);
    assert_eq!(asset.accumulated(date(2026, 1, 31)).unwrap(), 0);
}

#[test]
fn an_asset_from_the_beginbalans_depreciates_what_is_left_over_the_months_left() {
    // Taken into use 2024-09, five years; 24 months are gone at the beginbalans of 2026-09-01.
    let asset = straight(180_000, 72_000, date(2024, 9, 15), date(2026, 9, 1), 5);
    assert_eq!(asset.accumulated(date(2027, 8, 31)).unwrap(), 72_000 + 36_000);
    assert_eq!(asset.accumulated(date(2029, 8, 31)).unwrap(), 180_000);
    // A life that ended before the beginbalans writes off what is left in its first month.
    let asset = straight(50_000, 40_000, date(2015, 1, 1), date(2026, 9, 1), 5);
    assert_eq!(asset.accumulated(date(2026, 9, 30)).unwrap(), 50_000);
}

// NOTE: BW 2:10 lid 3, AWR art. 52 lid 4 (seven years after the boekjaar) and Wet OB 1968 art. 34a
// (nine years after the year of ingebruikname for an onroerende zaak of a btw-ondernemer).
#[test]
fn a_document_is_kept_until_the_latest_of_its_terms() {
    let boekjaar_end = date(2027, 8, 31);
    let kept = |onroerend, ondernemer, left_in| Kept {
        onroerend,
        ondernemer,
        in_use_on: date(2026, 10, 5),
        left_in,
    };
    assert_eq!(retention(boekjaar_end, &[]).unwrap(), Some(date(2034, 8, 31)));
    // While the asset is on the balance sheet the document stays current.
    assert_eq!(retention(boekjaar_end, &[kept(false, false, None)]).unwrap(), None);
    // Disposed in the boekjaar ending 2029-08-31: seven years after that.
    let left = Some(date(2029, 8, 31));
    assert_eq!(
        retention(boekjaar_end, &[kept(false, true, left)]).unwrap(),
        Some(date(2036, 8, 31))
    );
    // An onroerende zaak taken into use in 2026 by a btw-ondernemer: the end of 2035 at least.
    let early = Some(date(2027, 8, 31));
    assert_eq!(
        retention(boekjaar_end, &[kept(true, true, early)]).unwrap(),
        Some(date(2035, 12, 31))
    );
    assert_eq!(
        retention(boekjaar_end, &[kept(true, false, early)]).unwrap(),
        Some(date(2034, 8, 31))
    );
    // Disposed late, the seven years after the disposal outlast the nine of art. 34a.
    assert_eq!(
        retention(boekjaar_end, &[kept(true, true, left)]).unwrap(),
        Some(date(2036, 8, 31))
    );
}

fn rule() -> &'static Herziening {
    Herziening::on(date(2027, 8, 31)).expect("the vendored rule")
}

// NOTE: Uitvoeringsbeschikking OB 1968 art. 13 lid 3 and 4: a roerende zaak is herzien for a fifth
// a year over four boekjaren, and not while the deduction differs by ten percent or less.
#[test]
fn the_herziening_stays_out_within_ten_percent() {
    assert_eq!((rule().roerend_years, rule().roerend_share), (4, 5));
    assert_eq!((rule().onroerend_years, rule().onroerend_share), (9, 10));
    assert_eq!(rule().investeringsdienst_cents, 3_000_000);
    let year = |percent| herzien(rule(), 5, 1, 21_000, 21_000, percent).unwrap();
    assert_eq!(
        year(50),
        Herzien {
            share: 4_200,
            deducted: 4_200,
            allowed: 2_100,
            herziening: -2_100
        }
    );
    // 90 percent allows 3 780, exactly ten percent below 4 200: no herziening.
    assert_eq!(year(90).herziening, 0);
    assert_eq!(year(89).herziening, 3_738 - 4_200);
    // Nothing deducted at purchase, all of it allowed now: a fifth comes back.
    assert_eq!(herzien(rule(), 5, 1, 21_000, 0, 100).unwrap().herziening, 4_200);
}

// NOTE: Uitvoeringsbeschikking OB 1968 art. 13a: a taxed levering herziet the rest of the term at
// once as if the asset served taxed use only.
#[test]
fn a_taxed_levering_herziet_the_rest_of_the_term_at_once() {
    let levering = herzien(rule(), 5, 3, 21_000, 0, 100).unwrap();
    assert_eq!((levering.share, levering.herziening), (12_600, 12_600));
}

// A changed vendored law fails here until `python3 -I scripts/rules/herziening.py` regenerates the
// module.
#[test]
fn the_generated_herziening_matches_the_vendored_laws() {
    for (path, sha256) in SOURCES {
        let bytes = fs::read(path).unwrap();
        let hex: String = digest(&SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex, *sha256, "{path}");
    }
}

/// Buys an asset of `cents` on `on`: 0100 Inventaris against the bank.
pub(crate) async fn purchase(pen: &User, on: Date, cents: i64) -> laravel::Result<JournalEntry> {
    let lines = vec![
        line(account("0100").await?, Side::Debit, cents),
        line(account("1100").await?, Side::Credit, cents),
    ];
    JournalEntry::post(pen, SOURCE, NewEntry::new(on, "Geluidsinstallatie".to_owned(), lines)?).await
}

pub(crate) async fn line_of(entry: &JournalEntry, number: &str) -> laravel::Result<i64> {
    let account = account(number).await?;
    Ok(JournalLine::query()
        .filter(JournalLine::journal_entry_id.eq(entry.id) & JournalLine::account_id.eq(account))
        .first_or_fail()
        .await?
        .id)
}

pub(crate) async fn algemeen() -> laravel::Result<String> {
    Ok(Kostenplaats::query()
        .order_by(Kostenplaats::number)
        .first_or_fail()
        .await?
        .id
        .to_string())
}

pub(crate) fn make(line: i64, kostenplaats: &str) -> Value {
    json!({ "line": line, "name": "Geluidsinstallatie", "kind": "roerende_zaak", "kostenplaats": kostenplaats,
            "life": 3, "residual": 0 })
}

/// A vereniging with one asset of 1 200 euro bought on 2026-10-05, three years.
async fn with_asset(app: &Application) -> laravel::Result<(VerenigingId, User, JournalEntry)> {
    let (a, pen) = vereniging(app, "A").await?;
    let (entry, body) = a
        .scope(async || {
            let entry = purchase(&pen, date(2026, 10, 5), 120_000).await?;
            let line = line_of(&entry, "0100").await?;
            Ok((entry, make(line, &algemeen().await?)))
        })
        .await?;
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(body)
        .await
        .assert_redirect();

    Ok((a, pen, entry))
}

#[laravel::test]
async fn an_asset_takes_the_amount_and_date_of_its_line(app: Application) -> laravel::Result<()> {
    let (a, pen, entry) = with_asset(&app).await?;

    a.scope(async || {
        let asset = Asset::query().first_or_fail().await?;
        assert_eq!(
            (asset.cost, asset.in_use_on, asset.booked_on),
            (120_000, date(2026, 10, 5), date(2026, 10, 5))
        );
        assert_eq!(asset.kind, AssetKind::RoerendeZaak);
        assert_eq!(asset.decrypt_name().await?, "Geluidsinstallatie");
        assert!(
            !asset.name.windows(5).any(|bytes| bytes == b"Gelui"),
            "the name is stored encrypted"
        );
        let actions: Vec<_> = AuditRecord::query()
            .get()
            .await?
            .into_iter()
            .map(|r| r.action)
            .collect();
        assert!(actions.contains(&AuditAction::AssetMade));

        // A second asset of the same line is refused.
        let line = line_of(&entry, "0100").await?;
        Ok::<_, laravel::Error>(line)
    })
    .await?;
    let line = a.scope(async || line_of(&entry, "0100").await).await?;
    let kostenplaats = a.scope(algemeen).await?;
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(make(line, &kostenplaats))
        .await
        .assert_invalid_messages(&[("line", "assetLine")]);
    // So is the bank line, which is no asset account.
    let bank = a.scope(async || line_of(&entry, "1100").await).await?;
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(make(bank, &kostenplaats))
        .await
        .assert_invalid_messages(&[("line", "assetLine")]);

    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("VasteActiva/Index")
        .has_count("assets", 1)
        .equals("assets.0.cost", 120_000)
        .equals("assets.0.bookValue", 120_000)
        .has_count("pending", 0)
        .equals("groups.0.register", 120_000)
        .equals("groups.0.ledger", 120_000)
        .equals("groups.0.matches", true);

    Ok(())
}

#[laravel::test]
async fn a_line_without_an_asset_waits_in_the_register(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    a.scope(async || purchase(&pen, date(2026, 10, 5), 120_000).await.map(drop))
        .await?;

    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("assets", 0)
        .has_count("pending", 1)
        .equals("pending.0.cents", 120_000)
        .equals("pending.0.description", "Geluidsinstallatie")
        // Without an asset the register misses what the balans holds: a warning.
        .equals("groups.0.matches", false);

    Ok(())
}

#[laravel::test]
async fn the_penningmeester_confirms_one_depreciation_entry_for_the_year(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = with_asset(&app).await?;
    let boekjaar = a
        .scope(async || Ok(Boekjaar::query().first_or_fail().await?.id))
        .await?;

    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("depreciation.date", "2027-08-31")
        .equals("depreciation.total", 36_667)
        .equals("depreciation.booked", Value::Null);
    app.post("/vaste-activa/afschrijving")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "boekjaar": boekjaar }))
        .await
        .assert_redirect_back_without_errors();

    a.scope(async || {
        check_now().await?;
        let entry = JournalEntry::query()
            .order_by(JournalEntry::id.desc())
            .first_or_fail()
            .await?;
        assert_eq!(entry.booked_on, date(2027, 8, 31));
        let mut lines = Vec::new();
        for line in JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .order_by(JournalLine::id)
            .get()
            .await?
        {
            let number = Account::find_or_fail(line.account_id).await?.number;
            lines.push((number, line.amount, line.kostenplaats_id.is_some(), line.rgs_mutatie));
        }
        assert_eq!(
            lines,
            [
                ("4700".to_owned(), 36_667, true, None),
                ("0110".to_owned(), -36_667, false, Some("BMvaBeiCaeAfs".to_owned())),
            ]
        );

        Ok(())
    })
    .await?;
    // Booked once: a second confirmation finds nothing left.
    app.post("/vaste-activa/afschrijving")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "boekjaar": boekjaar }))
        .await
        .assert_invalid_messages(&[("boekjaar", "assetNothingToDepreciate")]);
    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("assets.0.depreciated", 36_667)
        .equals("assets.0.bookValue", 83_333)
        .equals("groups.0.ledger", 83_333)
        .equals("groups.0.matches", true)
        .equals("depreciation.booked.number", "2026-0002");

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_confirms_the_depreciation(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = with_asset(&app).await?;
    let (boekjaar, bestuur) = a
        .scope(async || {
            let bestuur = member("bestuur").await?;
            give_role(&pen, bestuur.id, Grant::Bestuur).await?;
            app::models::Role::set_may_book(&pen, bestuur.id, true).await?;
            Ok((Boekjaar::query().first_or_fail().await?.id, bestuur))
        })
        .await?;

    app.post("/vaste-activa/afschrijving")
        .acting_as(&bestuur)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "boekjaar": boekjaar }))
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn a_read_role_sees_the_register_and_changes_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen, entry) = with_asset(&app).await?;
    let (kascommissie, stranger, asset, line) = a
        .scope(async || {
            let kascommissie = member("kas").await?;
            give_role(
                &pen,
                kascommissie.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 9, 1),
                },
            )
            .await?;
            let stranger = member("lid").await?;
            let asset = Asset::query().first_or_fail().await?.id;
            Ok((kascommissie, stranger, asset, line_of(&entry, "0100").await?))
        })
        .await?;
    let kostenplaats = a.scope(algemeen).await?;

    app.get("/vaste-activa")
        .acting_as(&kascommissie)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canBook", false)
        .has_count("assets", 1);
    app.post(format!("/vaste-activa/{asset}/afvoering"))
        .acting_as(&kascommissie)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "date": "2026-12-15", "proceeds": 0 }))
        .await
        .assert_status(403);
    app.delete(format!("/vaste-activa/{asset}"))
        .acting_as(&kascommissie)
        .with_session(session(a))
        .from("/vaste-activa")
        .await
        .assert_status(403);
    app.post("/vaste-activa")
        .acting_as(&kascommissie)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(make(line, &kostenplaats))
        .await
        .assert_status(403);
    // A member without a role reads nothing of it.
    app.get("/vaste-activa")
        .acting_as(&stranger)
        .with_session(session(a))
        .await
        .assert_status(403);
    app.put("/settings/vaste-activa")
        .acting_as(&kascommissie)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "activeringsgrens": 45_000, "afschrijvingstermijn": 5 }))
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_asset(app: Application) -> laravel::Result<()> {
    let (a, _, entry) = with_asset(&app).await?;
    let (b, other) = vereniging(&app, "B").await?;
    let (asset, line) = a
        .scope(async || Ok((Asset::query().first_or_fail().await?.id, line_of(&entry, "0100").await?)))
        .await?;
    let kostenplaats = b.scope(algemeen).await?;

    app.get("/vaste-activa")
        .acting_as(&other)
        .with_session(session(b))
        .await
        .assert_inertia()
        .has_count("assets", 0)
        .has_count("pending", 0);
    app.post(format!("/vaste-activa/{asset}/afvoering"))
        .acting_as(&other)
        .with_session(session(b))
        .from("/vaste-activa")
        .json(json!({ "date": "2026-12-15", "proceeds": 0 }))
        .await
        .assert_status(404);
    app.delete(format!("/vaste-activa/{asset}"))
        .acting_as(&other)
        .with_session(session(b))
        .from("/vaste-activa")
        .await
        .assert_status(404);
    app.post("/vaste-activa")
        .acting_as(&other)
        .with_session(session(b))
        .from("/vaste-activa")
        .json(make(line, &kostenplaats))
        .await
        .assert_status(404);
    a.scope(async || {
        assert_eq!(Asset::query().count().await?, 1);
        Ok(())
    })
    .await?;

    Ok(())
}

pub(crate) async fn result_account(pen: &User) -> laravel::Result<AccountId> {
    let account = Account::add(
        pen,
        NewAccount {
            number: "4720".to_owned(),
            name: "Boekresultaat inventaris".to_owned(),
            name_en: "Result on disposal of equipment".to_owned(),
            rgs_code: "WAfsRvmBei".to_owned(),
            kostenplaats_id: None,
        },
    )
    .await?;

    Ok(account.id)
}

// NOTE: BW 2:368 lid 1: the disposal and the year's depreciation show apart; the difference with
// the book value is the result of the disposal.
#[laravel::test]
async fn a_sale_books_the_depreciation_so_far_and_the_loss(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = with_asset(&app).await?;
    let (asset, bank) = a
        .scope(async || Ok((Asset::query().first_or_fail().await?.id, account("1100").await?)))
        .await?;
    let sale = json!({ "date": "2026-12-15", "proceeds": 100_000, "account": bank.to_string() });

    // Without an account for the result OpenCash names the RGS code to add.
    app.post(format!("/vaste-activa/{asset}/afvoering"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(sale.clone())
        .await
        .assert_invalid_messages(&[("date", "assetNoAccount|WAfsRvmBei")]);
    a.scope(async || result_account(&pen).await.map(drop)).await?;
    // Proceeds without the account they arrive on are refused.
    app.post(format!("/vaste-activa/{asset}/afvoering"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "date": "2026-12-15", "proceeds": 100_000 }))
        .await
        .assert_invalid_messages(&[("account", "assetProceedsAccount")]);
    // A disposal before the purchase is refused.
    app.post(format!("/vaste-activa/{asset}/afvoering"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "date": "2026-10-01", "proceeds": 0 }))
        .await
        .assert_invalid_messages(&[("date", "assetTooEarly")]);
    // The preview shows the loss: three months of 36 written off, 110 000 left, 100 000 received.
    app.get(format!(
        "/vaste-activa?afvoeren={asset}&datum=2026-12-15&opbrengst=100000"
    ))
    .acting_as(&pen)
    .with_session(session(a))
    .await
    .assert_inertia()
    .equals("disposal.bookValue", 110_000)
    .equals("disposal.cents", -10_000);
    app.post(format!("/vaste-activa/{asset}/afvoering"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(sale)
        .await
        .assert_redirect_back_without_errors();

    a.scope(async || {
        check_now().await?;
        let disposed = Asset::query().first_or_fail().await?;
        assert_eq!(
            (disposed.disposed_on, disposed.proceeds),
            (Some(date(2026, 12, 15)), Some(100_000))
        );
        let entry = JournalEntry::find_or_fail(disposed.disposal_entry_id.unwrap()).await?;
        let mut lines = Vec::new();
        for line in JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .order_by(JournalLine::id)
            .get()
            .await?
        {
            lines.push((
                Account::find_or_fail(line.account_id).await?.number,
                line.amount,
                line.rgs_mutatie,
            ));
        }
        let code = |code: &str| Some(code.to_owned());
        assert_eq!(
            lines,
            [
                ("4700".to_owned(), 10_000, None),
                ("0110".to_owned(), -10_000, code("BMvaBeiCaeAfs")),
                ("0110".to_owned(), 10_000, code("BMvaBeiCaeDca")),
                ("0100".to_owned(), -120_000, code("BMvaBeiVvpDes")),
                ("1100".to_owned(), 100_000, None),
                ("4720".to_owned(), 10_000, None),
            ]
        );
        // The asset left the balance sheet in the boekjaar ending 2027-08-31: the documents of its
        // purchase are kept seven years after that.
        let purchase = JournalEntry::query().order_by(JournalEntry::id).first_or_fail().await?;
        assert_eq!(
            Asset::retention(&purchase, date(2027, 8, 31)).await?,
            Some(date(2034, 8, 31))
        );

        Ok(())
    })
    .await?;
    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("assets", 0)
        .has_count("pending", 0);
    // Disposed once.
    app.post(format!("/vaste-activa/{asset}/afvoering"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "date": "2026-12-16", "proceeds": 0 }))
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn a_disposal_above_the_book_value_books_a_gain(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = with_asset(&app).await?;
    let asset = a
        .scope(async || {
            result_account(&pen).await?;
            Asset::query().first_or_fail().await
        })
        .await?;

    a.scope(async || {
        assert_eq!(
            asset.disposal_result(date(2026, 12, 15), 115_000).await?,
            (110_000, 5_000)
        );
        assert_eq!(asset.disposal_result(date(2026, 12, 15), 110_000).await?, (110_000, 0));
        Ok(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn the_documents_of_a_standing_asset_stay_current(app: Application) -> laravel::Result<()> {
    let (a, _, entry) = with_asset(&app).await?;

    a.scope(async || {
        assert_eq!(Asset::retention(&entry, date(2027, 8, 31)).await?, None);
        Ok(())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn an_asset_goes_while_nothing_is_booked_for_it(app: Application) -> laravel::Result<()> {
    let (a, pen, _) = with_asset(&app).await?;
    let (asset, boekjaar) = a
        .scope(async || {
            Ok((
                Asset::query().first_or_fail().await?.id,
                Boekjaar::query().first_or_fail().await?.id,
            ))
        })
        .await?;

    app.post("/vaste-activa/afschrijving")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "boekjaar": boekjaar }))
        .await
        .assert_redirect_back_without_errors();
    app.delete(format!("/vaste-activa/{asset}"))
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .await
        .assert_invalid_messages(&[("asset", "assetKept")]);

    Ok(())
}

#[laravel::test]
async fn an_asset_from_the_beginbalans_fits_its_line(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let (line, kostenplaats) = a
        .scope(async || {
            let lines = vec![
                line(account("0100").await?, Side::Debit, 150_000),
                line(account("0500").await?, Side::Credit, 150_000),
            ];
            let entry = JournalEntry::post(
                &pen,
                SOURCE,
                NewEntry::new(date(2026, 9, 1), "Beginbalans".to_owned(), lines)?.opening(),
            )
            .await?;
            Ok((line_of(&entry, "0100").await?, algemeen().await?))
        })
        .await?;
    let opening = |cost: i64, depreciated: i64, purchased: &str| {
        json!({ "line": line, "name": "Tap-installatie", "kind": "roerende_zaak", "kostenplaats": kostenplaats,
                "life": 5, "residual": 0, "purchased": purchased, "cost": cost, "depreciated": depreciated })
    };

    // An asset of the beginbalans needs its own cost and date.
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(make(line, &kostenplaats))
        .await
        .assert_invalid_messages(&[("cost", "assetOpening")]);
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(opening(180_000, 72_000, "2024-09-15"))
        .await
        .assert_redirect_back_without_errors();
    // A second one would hold more than the line: 108 000 and 50 000 against 150 000.
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(opening(50_000, 0, "2025-02-01"))
        .await
        .assert_invalid_messages(&[("cost", "assetOpening")]);
    // An asset taken into use on or after the beginbalans is no older purchase.
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(opening(10_000, 0, "2026-09-01"))
        .await
        .assert_invalid_messages(&[("cost", "assetOpening")]);

    app.get("/beginbalans")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("assetLines.0.assets", 1)
        .equals("assetLines.0.cost", 150_000);
    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("assets.0.depreciated", 72_000)
        .equals("assets.0.bookValue", 108_000)
        .equals("depreciation.total", 36_000);

    Ok(())
}

#[laravel::test]
async fn the_penningmeester_sets_the_activeringsgrens_and_the_termijn(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    app.put("/settings/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "activeringsgrens": 0, "afschrijvingstermijn": 5 }))
        .await
        .assert_invalid(&["activeringsgrens"]);
    app.put("/settings/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "activeringsgrens": 45_000, "afschrijvingstermijn": 5 }))
        .await
        .assert_redirect_back_without_errors();
    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("settings.activeringsgrens", 45_000)
        .equals("settings.afschrijvingstermijn", 5);

    Ok(())
}

#[laravel::test]
async fn the_herziening_report_is_only_for_a_btw_ondernemer(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    app.get("/rapporten/herziening")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_status(404);
    a.scope(async || app::models::BtwStatus::set(&pen, date(2026, 9, 1), app::models::BtwPlicht::BtwPlichtig).await)
        .await?;
    app.get("/rapporten/herziening")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Rapporten/Herziening")
        .has_count("rows", 0);

    Ok(())
}
