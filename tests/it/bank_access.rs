// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::encryption::{self, rotation::ReplaceDataKey};
use app::models::{
    Account, AuditAction, AuditRecord, BankAccount, BankFile, BankValues, ForeignLine, Grant, Kostenplaats,
    KostenplaatsId, Role, User, VerenigingId,
};
use app::ponto::ForeignTransaction;
use laravel::db;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;
use opencash_bank::LineKey;
use serde_json::{Value, json};

use super::bank_import::{
    LINES, by_iban, camt, iban, imported, kept, lines, number, register, register_and_import, upload,
};
use super::database::with_own_database;
use super::documents::{session, stored as files};
use super::verenigingen::{give_role, member, vereniging};

// NOTE: docs/ARCHITECTURE.md 4.5: only the penningmeester imports and processes; every role reads
// Te verwerken, and a member without a role reaches none of it.
#[laravel::test]
async fn only_the_penningmeester_imports_registers_and_books(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let contributie = number(a, "8000").await?;
    let line = lines(a).await?[0].id;
    let (readers, outsider) = a
        .scope(async || {
            let bestuurslid = member("bestuurslid").await?;
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, bestuurslid.id, true).await?;
            let kas = member("kas").await?;
            give_role(
                &pen,
                kas.id,
                Grant::Kascommissie {
                    appointed_on: laravel::time::civil::date(2026, 10, 1),
                },
            )
            .await?;
            let aspirant = member("aspirant").await?;
            give_role(&pen, aspirant.id, Grant::AspirantPenningmeester).await?;
            Ok((vec![bestuurslid, kas, aspirant], member("lid").await?))
        })
        .await?;
    let statement = camt(&by_iban(&iban(1)), 108_450, "2026-10-01", "2026-10-02", &LINES, "EUR");

    for user in readers.iter().chain([&outsider]) {
        upload(&app, a, user, statement.clone()).await.assert_forbidden();
        register(&app, a, user, 5).await.assert_forbidden();
        app.post(format!("/te-verwerken/{line}/boeking"))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "account": contributie, "description": "Contributie" }))
            .await
            .assert_forbidden();
    }
    for reader in &readers {
        app.get("/te-verwerken")
            .acting_as(reader)
            .with_session(session(a))
            .await
            .assert_inertia()
            .has_count("lines", 2)
            .equals("canBook", false);
    }
    app.get("/te-verwerken")
        .acting_as(&outsider)
        .with_session(session(a))
        .await
        .assert_forbidden();
    assert_eq!(lines(a).await?.len(), 2);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));
    assert_eq!(kept(a).await?.len(), 1, "a refused upload is not kept");
    for reader in &readers {
        let listed = a.scope(async || BankFile::of(reader).await).await?;
        assert_eq!(listed.len(), 1, "every role lists the kept files");
    }
    let refused = a.scope(async || BankFile::of(&outsider).await).await;
    assert_eq!(refused.unwrap_err().status(), 403, "a member without a role lists none");

    Ok(())
}

#[laravel::test]
async fn another_vereniging_reaches_no_bank_account_or_line(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, _) = imported(&app, "A", 1).await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    register(&app, b, &pen_b, 7).await.assert_redirect();
    let line = lines(a).await?[0].id;
    let contributie = number(b, "8000").await?;

    upload(
        &app,
        b,
        &pen_b,
        camt(&by_iban(&iban(1)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
    )
    .await
    .assert_invalid(&["file"]);
    app.post(format!("/te-verwerken/{line}/boeking"))
        .acting_as(&pen_b)
        .with_session(session(b))
        .json(json!({ "account": contributie, "description": "Contributie" }))
        .await
        .assert_not_found();
    app.get("/te-verwerken")
        .acting_as(&pen_b)
        .with_session(session(b))
        .await
        .assert_inertia()
        .has_count("lines", 0)
        .has_count("accounts", 1);
    assert_eq!(lines(b).await?.len(), 0);
    assert!(lines(a).await?.iter().all(|line| line.journal_entry_id.is_none()));
    let listed = b.scope(async || BankFile::of(&pen_b).await).await?;
    assert!(listed.is_empty(), "another vereniging lists no kept file of A");

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.1 (#150): a new data key re-encrypts every field and rebuilds every
// blind index, so a statement imported before stays stored once afterwards.
#[laravel::test]
async fn a_new_data_key_keeps_each_line_once_and_readable(app: Application) -> laravel::Result<()> {
    // The rekey user works on its own connection, so this test commits its rows.
    with_own_database(&app, "a_new_data_key_keeps_each_line_once_and_", 4, &[], async |app| {
        let disk = storage::fake("local")?;
        let (a, pen) = super::encryption::vereniging(app, "A", "pen@example.test").await?;
        register_and_import(app, a, &pen, 1).await;
        let before = lines(a).await?;
        let sealed_before = files(&disk).await?;
        // A run queues the finishing run, which the test runs itself.
        let _queue = queue::fake();
        app.job(ReplaceDataKey {
            vereniging: a,
            finish: false,
        })
        .await
        .assert_succeeded();
        app.travel(16.minutes());
        app.job(ReplaceDataKey {
            vereniging: a,
            finish: true,
        })
        .await
        .assert_succeeded();

        let after = lines(a).await?;
        for (old, new) in before.iter().zip(&after) {
            assert_ne!(old.details, new.details, "the details are re-encrypted");
            assert_ne!(old.line_key, new.line_key, "the line key index is rebuilt");
        }
        let sealed_after = files(&disk).await?;
        assert_eq!(sealed_after.len(), 1);
        assert!(
            !sealed_before.contains(&sealed_after[0]),
            "the kept file is re-encrypted"
        );
        let file = kept(a).await?.remove(0);
        let original = app
            .scope(async || a.scope(async || file.original().await).await)
            .await?;
        assert_eq!(
            original,
            camt(&by_iban(&iban(1)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
            "the kept file opens under the new key"
        );
        upload(
            app,
            a,
            &pen,
            camt(&by_iban(&iban(1)), 100_000, "2026-09-30", "2026-10-01", &LINES, "EUR"),
        )
        .await
        .assert_redirect();
        assert_eq!(lines(a).await?.len(), 2, "the statement adds no line under the new key");
        // The user as stored now, with its fields under the new key.
        let pen = a
            .scope(async || User::query().filter(User::id.eq(pen.id)).first_or_fail().await)
            .await?;
        app.get("/te-verwerken")
            .acting_as(&pen)
            .with_session(session(a))
            .await
            .assert_inertia()
            .equals("lines.0.counterparty", "Synthetisch Lid")
            .equals("accounts.0.iban", grouped(&iban(1)))
            .equals("accounts.0.bankCode", "TEST");

        Ok(())
    })
    .await
}

/// An IBAN in groups of four, as the page shows it.
fn grouped(iban: &str) -> String {
    let chars: Vec<char> = iban.chars().collect();
    chars
        .chunks(4)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

async fn bank_owner(vereniging: VerenigingId) -> laravel::Result<Option<KostenplaatsId>> {
    let bank = number(vereniging, "1100").await?;
    vereniging
        .scope(async || Ok(Account::find_or_fail(bank).await?.kostenplaats_id))
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.5 (owner, 2026-12-15): a kostenplaats may have its own bank
// account; the penningmeester changes the link from Bankrekeningen as from Kostenplaatsen.
#[laravel::test]
async fn the_penningmeester_moves_a_bank_account_to_another_kostenplaats(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    register(&app, a, &pen, 1).await.assert_redirect();
    let (bank, almanak, reis, kas) = a
        .scope(async || {
            let almanak = Kostenplaats::add(&pen, 310, "Almanakcommissie").await?;
            let kas = Account::query()
                .filter(Account::number.eq("1000"))
                .first_or_fail()
                .await?
                .id;
            almanak.own_accounts(&pen, &[kas]).await?;
            Ok((
                BankAccount::query().first_or_fail().await?.id,
                almanak.id,
                Kostenplaats::add(&pen, 320, "Reiscommissie").await?.id,
                kas,
            ))
        })
        .await?;
    let put = |kostenplaats: Option<KostenplaatsId>| {
        app.put(format!("/settings/bankrekeningen/{bank}"))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "kostenplaats": kostenplaats }))
    };
    let changed = || async {
        let account = number(a, "1100").await?;
        a.scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::AccountChanged))
                .filter(AuditRecord::subject_id.eq(i64::from(account)))
                .count()
                .await
        })
        .await
    };

    put(Some(almanak)).await.assert_redirect();
    assert_eq!(bank_owner(a).await?, Some(almanak));
    app.get("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("accounts.0.kostenplaats.value", almanak.to_string())
        .equals("accounts.0.kostenplaats.number", "310")
        .equals("accounts.0.kostenplaats.name", "Almanakcommissie")
        .equals("accounts.0.bankCode", "TEST");
    put(Some(reis)).await.assert_redirect();
    assert_eq!(bank_owner(a).await?, Some(reis), "moved, not refused");
    put(Some(reis)).await.assert_redirect();
    assert_eq!(changed().await?, 3, "a move is two changes; the same kostenplaats none");
    put(None).await.assert_redirect();
    assert_eq!(bank_owner(a).await?, None);
    let kas_owner = a
        .scope(async || Ok(Account::find_or_fail(kas).await?.kostenplaats_id))
        .await?;
    assert_eq!(kas_owner, Some(almanak), "the kostenplaats keeps its other accounts");
    app.get("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("accounts.0.kostenplaats", Value::Null);

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.5 and 4.8: only the penningmeester links a kostenplaats to its own
// accounts, and only within the own vereniging.
#[laravel::test]
async fn only_the_penningmeester_changes_a_bank_accounts_kostenplaats(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    register(&app, a, &pen, 1).await.assert_redirect();
    register(&app, b, &pen_b, 2).await.assert_redirect();
    let (bank, almanak, bestuurslid, booker, nobody) = a
        .scope(async || {
            let bestuurslid = member("bestuurslid").await?;
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            let booker = member("booker").await?;
            give_role(&pen, booker.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            Ok((
                BankAccount::query().first_or_fail().await?.id,
                Kostenplaats::add(&pen, 310, "Almanakcommissie").await?.id,
                bestuurslid,
                booker,
                member("nobody").await?,
            ))
        })
        .await?;
    let (bank_b, feest_b) = b
        .scope(async || {
            Ok((
                BankAccount::query().first_or_fail().await?.id,
                Kostenplaats::add(&pen_b, 210, "Feest").await?.id,
            ))
        })
        .await?;
    let put = |user: &User, bank, kostenplaats: KostenplaatsId| {
        app.put(format!("/settings/bankrekeningen/{bank}"))
            .acting_as(user)
            .with_session(session(a))
            .json(json!({ "kostenplaats": kostenplaats }))
    };

    for user in [&bestuurslid, &booker, &nobody] {
        put(user, bank, almanak).await.assert_forbidden();
    }
    assert_eq!(bank_owner(a).await?, None);
    put(&pen, bank, feest_b).await.assert_invalid(&["kostenplaats"]);
    put(&pen, bank_b, almanak).await.assert_not_found();
    assert_eq!((bank_owner(a).await?, bank_owner(b).await?), (None, None));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.1 and 5.2 (#1105): the bank's values beside a booked line are a field
// of the vereniging like the line's own, so a new data key re-encrypts them too.
#[laravel::test]
async fn a_new_data_key_keeps_the_banks_values_of_a_booked_line_readable(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_new_data_key_keeps_the_banks_values", 4, &[], async |app| {
        let (a, pen) = super::encryption::vereniging(app, "A", "pen@example.test").await?;
        register_and_import(app, a, &pen, 1).await;
        let line = lines(a).await?.remove(0);
        let contributie = number(a, "8000").await?;
        app.post(format!("/te-verwerken/{}/boeking", line.id))
            .acting_as(&pen)
            .with_session(session(a))
            .json(json!({ "account": contributie, "description": "Contributie" }))
            .await
            .assert_redirect();
        let bank = a
            .scope(async || {
                Ok::<_, laravel::Error>(BankValues {
                    booked_on: line.booked_on,
                    cents: line.cents,
                    details: line.decrypt_details().await?,
                })
            })
            .await?;
        let id = line.id;
        let record = format!("bank_lines/{id}/bank_changes");
        let sealed = encryption::encrypt(a, &record, &serde_json::to_vec(&bank)?).await?;
        a.scope(async || {
            db::query!("UPDATE bank_lines SET bank_changes = {sealed} WHERE id = {id}")
                .update()
                .await
                .map(drop)
        })
        .await?;

        let _queue = queue::fake();
        for finish in [false, true] {
            app.job(ReplaceDataKey { vereniging: a, finish })
                .await
                .assert_succeeded();
            app.travel(16.minutes());
        }

        let after = lines(a).await?;
        let stored = after.iter().find(|stored| stored.id == id).expect("the booked line");
        assert_ne!(stored.bank_changes.as_deref(), Some(sealed.as_slice()), "re-encrypted");
        let read = app
            .scope(async || a.scope(async || stored.bank_values().await).await)
            .await?;
        assert_eq!(read, Some(bank));

        Ok(())
    })
    .await
}

// NOTE: #1124: the key and the details of a line in another currency are re-encrypted, and its
// blind index rebuilt, so the line stays readable and is still stored once under a new data key.
#[laravel::test]
async fn a_new_data_key_keeps_a_line_in_another_currency_readable(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "a_new_data_key_keeps_a_foreign_line", 4, &[], async |app| {
        let (a, pen) = super::encryption::vereniging(app, "A", "pen@example.test").await?;
        register_and_import(app, a, &pen, 1).await;
        let line = ForeignTransaction {
            key: LineKey::ponto("00000000-0000-4000-8000-0000000071f9").expect("a Ponto id"),
            booked_on: jiff::civil::date(2026, 10, 5),
            currency: "GBP".to_owned(),
            amount: "40.25".to_owned(),
            counterparty: Some("Synthetic Supplier".to_owned()),
            account: None,
            description: "Order 12".to_owned(),
        };
        let store = || async {
            a.scope(async || {
                let bank = BankAccount::query().first_or_fail().await?.id;
                ForeignLine::store_read(
                    a,
                    bank,
                    laravel::time::civil::date(2026, 9, 1),
                    std::slice::from_ref(&line),
                    "test",
                )
                .await?;
                ForeignLine::query().get().await
            })
            .await
        };
        let before = store().await?;
        assert_eq!(before.len(), 1);

        let _queue = queue::fake();
        for finish in [false, true] {
            app.job(ReplaceDataKey { vereniging: a, finish })
                .await
                .assert_succeeded();
            app.travel(16.minutes());
        }

        // A fresh scope, so the keys are read again after the replacement.
        let after = app.scope(store).await?;
        assert_eq!(after.len(), 1, "the line is still stored once");
        assert_ne!(after[0].details, before[0].details, "re-encrypted");
        assert_ne!(after[0].key_index, before[0].key_index, "reindexed");
        let details = app
            .scope(async || a.scope(async || after[0].decrypt_details().await).await)
            .await?;
        assert_eq!(details.counterparty.as_deref(), Some("Synthetic Supplier"));
        assert_eq!(details.description, "Order 12");

        Ok(())
    })
    .await
}

#[laravel::test]
async fn te_verwerken_shows_the_lines_of_the_bank_account_it_names(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = imported(&app, "A", 1).await?;
    let savings = number(a, "1110").await?;
    app.post("/settings/bankrekeningen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(json!({ "account": savings, "iban": iban(2), "own": true }))
        .await
        .assert_redirect();
    let (b, pen_b) = vereniging(&app, "B").await?;
    register(&app, b, &pen_b, 3).await.assert_redirect();
    let with_lines = lines(a).await?[0].bank_account_id;
    let banks = a.scope(async || BankAccount::of(a).await).await?;
    let empty = banks
        .iter()
        .find(|bank| bank.id != with_lines)
        .expect("two accounts")
        .id;
    let of_b = b.scope(async || BankAccount::of(b).await).await?[0].id;
    let bestuurslid = a
        .scope(async || {
            let bestuurslid = member("bestuurslid").await?;
            give_role(&pen, bestuurslid.id, Grant::Bestuur).await?;
            Ok(bestuurslid)
        })
        .await?;

    for user in [&pen, &bestuurslid] {
        let show = |query: String| {
            app.get(format!("/te-verwerken{query}"))
                .acting_as(user)
                .with_session(session(a))
        };
        show(String::new())
            .await
            .assert_inertia()
            .has_count("lines", 2)
            .has_count("accounts", 2)
            .equals("rekening", Value::Null);
        show(format!("?rekening={with_lines}"))
            .await
            .assert_inertia()
            .has_count("lines", 2)
            .has_count("accounts", 2)
            .equals("rekening", json!(with_lines));
        show(format!("?rekening={empty}"))
            .await
            .assert_inertia()
            .has_count("lines", 0)
            .has_count("accounts", 2)
            .equals("rekening", json!(empty));
        show(format!("?rekening={of_b}")).await.assert_not_found();
    }

    Ok(())
}
