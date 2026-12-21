// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A fixed asset made with the booking that buys it: Geld uit and Te verwerken on an asset account.

use app::models::{
    Account, Asset, AssetKind, BtwPlicht, BtwStatus, Grant, JournalEntry, JournalLine, Kostenplaats, NewAsset,
    NewEntry, User, VerenigingId,
};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use opencash_money::Side;
use serde_json::{Value, json};

use super::assets::{algemeen, session};
use super::bank_import::{imported, lines};
use super::database::check_now;
use super::journal::{SOURCE, account, line};
use super::verenigingen::{give_role, member, vereniging};

async fn id(number: &str) -> laravel::Result<String> {
    Ok(account(number).await?.to_string())
}

fn uit(bank: &str, lines: Value) -> Value {
    json!({ "kind": "uit", "date": "2026-10-05", "description": "Beamer", "from": bank, "lines": lines })
}

/// A btw-plichtige vereniging with its bank, asset and cost accounts and its first kostenplaats.
async fn plichtig(app: &Application) -> laravel::Result<(VerenigingId, User, [String; 5])> {
    let (a, pen) = vereniging(app, "A").await?;
    let ids = a
        .scope(async || {
            BtwStatus::set(&pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await?;
            Ok([
                id("1100").await?,
                id("0100").await?,
                id("4040").await?,
                id("4010").await?,
                algemeen().await?,
            ])
        })
        .await?;

    Ok((a, pen, ids))
}

// NOTE: BW 2:366 and 2:384 lid 1: the purchase is a vaste activa at its cost; Wet OB 1968 art. 15:
// its btw is voorbelasting, which the asset keeps for the herziening (Uitvoeringsbeschikking OB 1968
// art. 13).
#[laravel::test]
async fn geld_uit_on_an_asset_account_makes_the_asset_with_the_entry(app: Application) -> laravel::Result<()> {
    let (a, pen, [bank, inventaris, _, _, kostenplaats]) = plichtig(&app).await?;

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(uit(
            &bank,
            json!([{ "account": inventaris, "kostenplaats": kostenplaats, "cents": "121000", "btw": "hoog",
                     "asset": { "name": "Beamer", "life": 5 } }]),
        ))
        .await
        .assert_redirect_to("/boekingen");

    a.scope(async || {
        check_now().await?;
        let entry = JournalEntry::query().first_or_fail().await?;
        let mut posted = Vec::new();
        for line in JournalLine::query()
            .filter(JournalLine::journal_entry_id.eq(entry.id))
            .order_by(JournalLine::id)
            .get()
            .await?
        {
            let account = Account::find_or_fail(line.account_id).await?;
            posted.push((account.rgs_code, line.amount.get(), line.kostenplaats_id));
        }
        // The asset line carries no kostenplaats: the asset holds it.
        assert_eq!(
            posted,
            [
                ("BMvaBeiVvp".to_owned(), 100_000, None),
                ("BSchBepBoo".to_owned(), 21_000, None),
                (
                    Account::find_or_fail(account("1100").await?).await?.rgs_code,
                    -121_000,
                    None
                ),
            ]
        );
        let asset = Asset::query().first_or_fail().await?;
        assert_eq!(asset.decrypt_name().await?, "Beamer");
        assert_eq!(
            (
                asset.cost.get(),
                asset.btw.get(),
                asset.btw_deducted.get(),
                asset.residual.get()
            ),
            (100_000, 21_000, 21_000, 0)
        );
        assert_eq!((asset.kind, asset.life_years), (AssetKind::RoerendeZaak, 5));
        assert_eq!(asset.kostenplaats_id.to_string(), kostenplaats);
        assert_eq!(asset.in_use_on, date(2026, 10, 5));
        Ok(())
    })
    .await?;
    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("assets", 1)
        .has_count("pending", 0)
        .equals("groups.0.matches", true);

    Ok(())
}

#[laravel::test]
async fn the_asset_of_a_line_needs_its_kostenplaats_a_name_and_a_life(app: Application) -> laravel::Result<()> {
    let (a, pen, [bank, inventaris, kleine, _, kostenplaats]) = plichtig(&app).await?;
    let made = json!({ "name": "Beamer", "life": 5 });
    let refused = async |body: Value, field: &str| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
            .await
            .assert_invalid(&[field]);
    };

    refused(
        uit(
            &bank,
            json!([{ "account": inventaris, "cents": "60000", "asset": made }]),
        ),
        "lines.0.kostenplaats",
    )
    .await;
    refused(
        uit(
            &bank,
            json!([{ "account": inventaris, "kostenplaats": kostenplaats, "cents": "60000",
                     "asset": { "name": "Beamer", "life": 0 } }]),
        ),
        "lines.0.asset.life",
    )
    .await;
    refused(
        uit(
            &bank,
            json!([{ "account": inventaris, "kostenplaats": kostenplaats, "cents": "60000",
                     "asset": { "name": "", "life": 5 } }]),
        ),
        "lines.0.asset.name",
    )
    .await;
    // Only a line on an asset account makes one, and only money out.
    refused(
        uit(
            &bank,
            json!([{ "account": kleine, "kostenplaats": kostenplaats, "cents": "60000", "asset": made }]),
        ),
        "lines.0.asset",
    )
    .await;
    refused(
        json!({ "kind": "memoriaal", "date": "2026-10-05", "description": "Beamer", "lines": [
            { "account": inventaris, "debit": 60_000, "asset": made },
            { "account": bank, "credit": 60_000 },
        ] }),
        "lines.0.asset",
    )
    .await;
    refused(
        json!({ "kind": "in", "date": "2026-10-05", "description": "Beamer", "from": bank, "lines": [
            { "account": inventaris, "kostenplaats": kostenplaats, "cents": "60000", "asset": made },
        ] }),
        "lines.0.asset",
    )
    .await;
    // A subkostenplaats belongs to a result line, never to the asset.
    refused(
        uit(
            &bank,
            json!([{ "account": inventaris, "kostenplaats": kostenplaats, "subkostenplaats": "1",
                     "cents": "60000", "asset": made }]),
        ),
        "lines.0.subkostenplaats",
    )
    .await;

    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        assert_eq!(Asset::query().count().await?, 0);
        Ok(())
    })
    .await?;

    // Without the asset the line books on the asset account and waits under Nog geen activum.
    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(uit(
            &bank,
            json!([{ "account": inventaris, "kostenplaats": kostenplaats, "cents": "60000" }]),
        ))
        .await
        .assert_redirect_to("/boekingen");
    app.get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("pending", 1)
        .equals("pending.0.cents", 60_000)
        .equals("pending.0.plichtig", true)
        .equals("pending.0.btw", 0);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.12: an entry and the asset it makes are kept together or not at all.
#[laravel::test]
async fn an_asset_that_cannot_be_made_takes_its_entry_with_it(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

    a.scope(async || {
        let kostenplaats = Kostenplaats::query()
            .order_by(Kostenplaats::number)
            .first_or_fail()
            .await?
            .id;
        let lines = vec![
            line(account("0100").await?, Side::Debit, 60_000),
            line(account("1100").await?, Side::Credit, 60_000),
        ];
        // The credit line on the bank cannot become an asset, so the database refuses the asset.
        let entry = NewEntry::new(date(2026, 10, 5), "Beamer".to_owned(), lines)?.making(vec![(
            1,
            NewAsset {
                name: "Beamer".to_owned(),
                kind: AssetKind::RoerendeZaak,
                kostenplaats,
                life_years: 5,
                residual: 0,
                btw: Some(0),
                btw_deducted: Some(0),
                opening: None,
            },
        )]);
        assert!(JournalEntry::post(&pen, SOURCE, entry).await.is_err());
        assert_eq!(JournalEntry::query().count().await?, 0, "the entry is not posted");
        assert_eq!(JournalLine::query().count().await?, 0);
        assert_eq!(Asset::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_whoever_books_makes_an_asset_and_only_in_the_own_vereniging(app: Application) -> laravel::Result<()> {
    let (a, pen, [bank, inventaris, _, _, kostenplaats]) = plichtig(&app).await?;
    let (b, other) = vereniging(&app, "B").await?;
    let kascommissie = a
        .scope(async || {
            let holder = member("kas").await?;
            give_role(
                &pen,
                holder.id,
                Grant::Kascommissie {
                    appointed_on: date(2026, 9, 1),
                },
            )
            .await?;
            Ok(holder)
        })
        .await?;
    let body = uit(
        &bank,
        json!([{ "account": inventaris, "kostenplaats": kostenplaats, "cents": "60000",
                 "asset": { "name": "Beamer", "life": 5 } }]),
    );

    app.post("/boekingen")
        .acting_as(&kascommissie)
        .with_session(session(a))
        .json(body.clone())
        .await
        .assert_status(403);
    // B's form names A's accounts and kostenplaats, which B does not have.
    app.post("/boekingen")
        .acting_as(&other)
        .with_session(session(b))
        .json(body)
        .await
        .assert_invalid(&["from"]);
    let b_bank = b.scope(async || id("1100").await).await?;
    let b_inventaris = b.scope(async || id("0100").await).await?;
    app.post("/boekingen")
        .acting_as(&other)
        .with_session(session(b))
        .json(uit(
            &b_bank,
            json!([{ "account": b_inventaris, "kostenplaats": kostenplaats, "cents": "60000",
                     "asset": { "name": "Beamer", "life": 5 } }]),
        ))
        .await
        .assert_invalid(&["lines.0.kostenplaats"]);

    for vereniging in [a, b] {
        vereniging
            .scope(async || {
                assert_eq!(JournalEntry::query().count().await?, 0);
                assert_eq!(Asset::query().count().await?, 0);
                Ok(())
            })
            .await?;
    }

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 6: a bank line books through the checks of the booking forms, so money
// out on an asset account makes its asset the same way.
#[laravel::test]
async fn a_bank_line_on_an_asset_account_makes_the_asset(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let waiting = lines(a).await?;
    let (incoming, outgoing) = (waiting[0].id, waiting[1].id);
    let (inventaris, kostenplaats) = a
        .scope(async || Ok::<_, laravel::Error>((id("0100").await?, algemeen().await?)))
        .await?;
    let book = |line, body: Value| {
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(body)
    };
    let made = json!({ "name": "Drukpers", "life": 4 });

    book(
        outgoing,
        json!({ "account": inventaris, "description": "Drukpers", "asset": made }),
    )
    .await
    .assert_invalid(&["lines.0.kostenplaats"]);
    book(
        incoming,
        json!({ "account": inventaris, "kostenplaats": kostenplaats, "description": "Terug", "asset": made }),
    )
    .await
    .assert_invalid(&["lines.0.asset"]);
    book(
        outgoing,
        json!({ "account": inventaris, "kostenplaats": kostenplaats, "description": "Drukpers", "asset": made }),
    )
    .await
    .assert_redirect();

    a.scope(async || {
        check_now().await?;
        let asset = Asset::query().first_or_fail().await?;
        assert_eq!(asset.decrypt_name().await?, "Drukpers");
        assert_eq!((asset.cost.get(), asset.btw.get(), asset.life_years), (4_050, 0, 4));
        assert_eq!(asset.in_use_on, date(2026, 10, 1));
        assert_eq!(JournalEntry::query().count().await?, 1);
        Ok(())
    })
    .await
}

// NOTE: the hints compare with the vereniging's own activeringsgrens (BW 2:362 lid 1), so the form
// learns which accounts hold assets and small purchases, and no grens while none is set.
#[laravel::test]
async fn the_forms_know_the_asset_and_small_purchase_accounts(app: Application) -> laravel::Result<()> {
    let (a, pen, [_, inventaris, kleine, food, _]) = plichtig(&app).await?;
    let flags = |accounts: &Value, wanted: &str| -> (bool, bool) {
        let found = accounts
            .as_array()
            .and_then(|accounts| {
                accounts
                    .iter()
                    .find(|account| account["value"] == json!(wanted.parse::<i64>().unwrap_or_default()))
            })
            .cloned()
            .unwrap_or_default();
        (found["asset"] == json!(true), found["small"] == json!(true))
    };

    let form = app
        .get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("assetSettings.activeringsgrens", Value::Null)
        .equals("assetSettings.afschrijvingstermijn", Value::Null)
        .prop("accounts")
        .cloned()
        .unwrap_or_default();
    assert_eq!(flags(&form, &inventaris), (true, false));
    assert_eq!(flags(&form, &kleine), (false, true));
    assert_eq!(flags(&form, &food), (false, false));

    app.put("/settings/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(json!({ "activeringsgrens": 45_000, "afschrijvingstermijn": 5 }))
        .await
        .assert_redirect();
    app.get("/boekingen/nieuw")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("assetSettings.activeringsgrens", 45_000)
        .equals("assetSettings.afschrijvingstermijn", 5);
    let ledger = app
        .get("/te-verwerken")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("assetSettings.activeringsgrens", 45_000)
        .prop("ledgerAccounts")
        .cloned()
        .unwrap_or_default();
    assert_eq!(flags(&ledger, &inventaris), (true, false));
    assert_eq!(flags(&ledger, &kleine), (false, true));

    Ok(())
}

// NOTE: Uitvoeringsbeschikking OB 1968 art. 13: a btw-plichtige vereniging states the voorbelasting
// of an asset; the dialog takes it from the entry when the line is its only purchase.
#[laravel::test]
async fn an_asset_made_later_takes_the_btw_of_its_entry_or_asks_it(app: Application) -> laravel::Result<()> {
    let (a, pen, [bank, inventaris, _, food, kostenplaats]) = plichtig(&app).await?;
    let post = async |lines: Value| {
        app.post("/boekingen")
            .acting_as(&pen)
            .with_session(session(a))
            .json(uit(&bank, lines))
            .await
            .assert_redirect_to("/boekingen");
    };
    post(json!([{ "account": inventaris, "kostenplaats": kostenplaats, "cents": "121000", "btw": "hoog" }])).await;
    post(json!([
        { "account": inventaris, "kostenplaats": kostenplaats, "cents": "60500", "btw": "hoog" },
        { "account": food, "kostenplaats": kostenplaats, "cents": "1210", "btw": "hoog" },
    ]))
    .await;

    let page = app
        .get("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("pending", 2)
        .prop("pending")
        .cloned()
        .unwrap_or_default();
    let of = |cents: i64| {
        page.as_array()
            .and_then(|rows| rows.iter().find(|row| row["cents"] == json!(cents)))
            .cloned()
            .unwrap_or_default()
    };
    let (alone, mixed) = (of(100_000), of(50_000));
    assert_eq!(
        (alone["plichtig"].clone(), alone["btw"].clone()),
        (json!(true), json!(21_000))
    );
    // Two purchases share the voorbelasting line, so the penningmeester types the asset's part.
    assert_eq!(
        (mixed["plichtig"].clone(), mixed["btw"].clone()),
        (json!(true), Value::Null)
    );

    let make = |line: &Value, btw: Value| {
        json!({ "line": line, "name": "Beamer", "kind": "roerende_zaak", "kostenplaats": kostenplaats,
                "life": 5, "residual": 0, "btw": btw, "btw_deducted": btw })
    };
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(make(&mixed["line"], Value::Null))
        .await
        .assert_invalid_messages(&[("btw", "required")]);
    app.post("/vaste-activa")
        .acting_as(&pen)
        .with_session(session(a))
        .from("/vaste-activa")
        .json(make(&mixed["line"], json!(10_500)))
        .await
        .assert_redirect();
    a.scope(async || {
        let asset = Asset::query().first_or_fail().await?;
        assert_eq!((asset.cost.get(), asset.btw.get()), (50_000, 10_500));
        Ok(())
    })
    .await?;
    Ok(())
}
