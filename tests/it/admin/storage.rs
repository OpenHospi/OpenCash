// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The storage each vereniging's documents take per boekjaar, as the team reads it: a count and an
//! encrypted size, the median over every row and a mark far above it (#1165).

use app::models::Document;
use laravel::http::client::Attachment;
use laravel::storage::{self, FakeDisk};

use super::*;
use crate::documents::{pdf, photo, session, stored_size};
use crate::roles::Cast;

async fn upload(app: &Application, cast: &Cast, file: Vec<u8>, name: &str) {
    app.post("/documenten")
        .acting_as(&cast.pen)
        .with_session(session(cast.id))
        .attach("files[]", Attachment::from_data(file, name))
        .await
        .assert_redirect();
}

/// The documents of `cast` with their size on the fake disk, which their stored size matches.
async fn on_disk(disk: &FakeDisk, cast: &Cast) -> laravel::Result<(i64, i64)> {
    let documents = cast.id.scope(async || Document::query().get().await).await?;
    let mut size = 0;
    for document in &documents {
        let stored = stored_size(disk, document).await?;
        assert_eq!(document.stored_bytes, stored, "the stored size is the size on the disk");
        size += stored;
    }
    Ok((i64::try_from(documents.len())?, size))
}

/// The start of the boekjaar of `cast` that holds today, as the vereniging itself reads it.
async fn this_boekjaar(cast: &Cast) -> laravel::Result<Option<String>> {
    cast.id
        .scope(async || {
            db::query!(
                "SELECT starts_on::text FROM boekjaren
                  WHERE (now() AT TIME ZONE 'Europe/Amsterdam')::date BETWEEN starts_on AND ends_on"
            )
            .scalar::<String>()
            .await
        })
        .await
}

// NOTE: docs/ARCHITECTURE.md 4.1: the team sees counts and encrypted sizes per vereniging and
// boekjaar, and a vereniging far above the median is marked for a look.
#[laravel::test]
async fn the_team_reads_the_storage_per_vereniging_and_boekjaar(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_document_storage", 4, &SIGN_IN, async |app| {
        let disk = storage::fake("local")?;
        let a = Cast::new(app, "A").await?;
        let b = Cast::new(app, "B").await?;
        let c = Cast::new(app, "C").await?;
        upload(app, &a, pdf(), "factuur-a.pdf").await;
        upload(app, &b, pdf(), "factuur-b.pdf").await;
        for index in 0..8 {
            upload(app, &c, photo(), &format!("bon-{index}.png")).await;
        }

        let google = Google::new();
        let support = signed_in(app, &google, &SUPPORTER).await;
        let response = app.get("/admin/opslag").with_cookies_from(&support).await;
        let page = response.assert_ok().assert_inertia();
        let rows = page.prop("rows").and_then(Value::as_array).cloned().expect("rows");
        let row_of = |cast: &Cast| {
            rows.iter()
                .find(|row| row["verenigingId"] == json!(cast.id))
                .cloned()
                .expect("a row of the vereniging")
        };
        let mut sizes = Vec::new();
        for (cast, outlier) in [(&a, false), (&b, false), (&c, true)] {
            let (documents, size) = on_disk(&disk, cast).await?;
            let row = row_of(cast);
            assert_eq!(row["documents"], json!(documents));
            assert_eq!(row["storedBytes"], json!(size));
            assert_eq!(row["outlier"], json!(outlier), "{row}");
            assert_eq!(row["startsOn"], json!(this_boekjaar(cast).await?));
            sizes.push(size);
        }
        sizes.sort_unstable();
        assert_eq!(page.prop("median"), Some(&json!(sizes[1])));
        assert_eq!(rows[0]["verenigingId"], json!(c.id), "the largest comes first");

        // Counts and sizes only: no file name, content or amount reaches the page.
        let mut keys: Vec<&str> = rows[0]
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "boekjaarId",
                "documents",
                "endsOn",
                "name",
                "outlier",
                "startsOn",
                "storedBytes",
                "verenigingId"
            ]
        );
        assert!(!response.text().contains("factuur-a.pdf"));

        let named = app
            .get("/admin/opslag?zoek=b&sort=documenten&dir=asc")
            .with_cookies_from(&support)
            .await;
        let named = named.assert_ok().assert_inertia();
        let rows = named.prop("rows").and_then(Value::as_array).cloned().expect("rows");
        assert!(rows.iter().all(|row| row["verenigingId"] == json!(b.id)), "{rows:?}");
        assert_eq!(
            named.prop("median"),
            Some(&json!(sizes[1])),
            "the median counts every row"
        );
        assert_eq!(named.prop("table.page.total"), Some(&json!(rows.len())));

        // The list of verenigingen carries metadata only, searched and filtered on the server.
        let listed = app
            .get("/admin?zoek=b&status[]=active")
            .with_cookies_from(&support)
            .await;
        let listed = listed.assert_ok().assert_inertia();
        let verenigingen = listed.prop("rows").and_then(Value::as_array).cloned().expect("rows");
        assert_eq!(verenigingen.len(), 1);
        assert_eq!(verenigingen[0]["id"], json!(b.id));
        let mut keys: Vec<&str> = verenigingen[0]
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["documents", "id", "journal_entries", "name", "status", "users"]);
        assert_eq!(listed.prop("table.facets.status.counts.active"), Some(&json!(1)));
        assert_eq!(audited(AdminAction::SignedIn).await?.len(), 1);

        // Without a dashboard sign-in, the overview is not reached.
        app.get("/admin/opslag").await.assert_redirect_to("/admin/sign-in");
        app.get("/admin/opslag")
            .acting_as(&a.pen)
            .with_session(session(a.id))
            .await
            .assert_redirect_to("/admin/sign-in");

        Ok(())
    })
    .await
}

// NOTE: tenant-isolation-and-encryption.md and docs/ARCHITECTURE.md 4.1: the admin user reads the
// storage view's counts and sizes, and no document, file name, boekjaar or ledger row.
#[laravel::test]
async fn the_admin_user_reads_counts_and_sizes_only(app: Application) -> laravel::Result<()> {
    with_own_database(&app, "admin_document_storage_columns", 2, &[], async |_| {
        let columns = db::using_connection(ADMIN_CONNECTION, async {
            db::query!(
                "SELECT column_name::text FROM information_schema.columns
                  WHERE table_name = 'admin_document_storage' ORDER BY ordinal_position"
            )
            .select_as::<String>()
            .await
        })
        .await?;
        assert_eq!(
            columns,
            [
                "vereniging_id",
                "name",
                "boekjaar_id",
                "starts_on",
                "ends_on",
                "documents",
                "stored_bytes"
            ]
        );
        for statement in [
            "SELECT name FROM documents",
            "SELECT stored_bytes FROM documents",
            "SELECT * FROM boekjaren",
            "SELECT * FROM journal_entries",
            "SELECT * FROM journal_lines",
        ] {
            let refused = db::using_connection(ADMIN_CONNECTION, async {
                db::transaction(async |tx| tx.query(db::AssertSqlSafe(statement)).unprepared().await.map(drop)).await
            })
            .await
            .expect_err(statement);
            assert!(
                refused.to_string().contains("permission denied"),
                "{statement}: {refused}"
            );
        }
        // The app's own user cannot read the view.
        let refused = db::transaction(async |tx| {
            tx.query("SET LOCAL ROLE opencash; SELECT * FROM admin_document_storage")
                .unprepared()
                .await
                .map(drop)
        })
        .await
        .unwrap_err();
        assert!(refused.to_string().contains("permission denied"), "{refused}");

        Ok(())
    })
    .await
}
