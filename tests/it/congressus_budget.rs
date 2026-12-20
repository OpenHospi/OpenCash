// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The request budget of one vereniging (#1054): a large synthetic administration of 1,500 members
//! and 2,000 sale invoices costs Congressus a few dozen requests a night, and a member webhook one.

use std::sync::{Arc, Mutex};

use app::models::{CongressusMemberChange, CongressusMemberSync, CongressusSync};
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::congressus_sync::{invoice, with_key};
use crate::verenigingen::vereniging;

const MEMBERS: i64 = 1_500;
const INVOICES: i64 = 2_000;
/// The most requests one night may cost a vereniging of this size.
// NOTE: decided on #1054 (owner, 2026-12-19): about 30 to 50 requests per vereniging per day,
// against the 10,000 an hour Congressus API v30 "Rate limiting" allows each administration.
const NIGHT_BUDGET: usize = 50;

fn member(id: i64) -> Value {
    let status = json!({ "status_id": 1, "archived": false, "deceased": false });
    json!({ "id": id, "username": format!("L{id}"), "first_name": "Synthetisch", "status": status })
}

/// One page of `items` as Congressus answers it, by the `page` and `page_size` of `request`.
fn paged(request: &Request, items: &[Value]) -> Value {
    let number = |name: &str, default: usize| {
        request
            .url()
            .split(['?', '&'])
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(default)
    };
    let (page, size) = (number("page", 1), number("page_size", 25));
    let data: Vec<Value> = items.iter().skip((page - 1) * size).take(size).cloned().collect();
    let next = page * size < items.len();

    json!({ "data": data, "has_next": next, "next_num": next.then_some(page + 1), "has_prev": page > 1, "total": items.len() })
}

/// Fakes a Congressus administration of [`MEMBERS`] members and the sale invoices `invoices` holds,
/// newest change first when asked by `order=modified:desc`.
fn administration(invoices: &Arc<Mutex<Vec<Value>>>) -> client::HttpFake {
    let members: Vec<Value> = (1..=MEMBERS).map(member).collect();
    let one = members.clone();
    let invoices = Arc::clone(invoices);
    let openbao = laravel::config()
        .section::<app::config::services::OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with(
            "api.congressus.nl/v30/vat-categories*",
            json!({ "data": [], "has_next": false }),
        )
        .with(
            "api.congressus.nl/v30/member-statuses*",
            json!({ "data": [{ "id": 1, "name": "Lid", "archived": false, "deceased": false }], "has_next": false }),
        )
        .with(
            "api.congressus.nl/v30/webhooks*",
            json!({ "id": 1, "signing_secret": "synthetic" }),
        )
        .with("api.congressus.nl/v30/members/*", move |request: &Request| {
            let id = request.url().rsplit('/').next().and_then(|id| id.parse::<usize>().ok());
            client::response().json(id.and_then(|id| one.get(id - 1).cloned()).unwrap_or(Value::Null))
        })
        .with("api.congressus.nl/v30/members*", move |request: &Request| {
            client::response().json(paged(request, &members))
        })
        .with("api.congressus.nl/v30/sale-invoices*", move |request: &Request| {
            let mut listed = invoices.lock().expect("the invoices").clone();
            if request.url().contains("order=modified%3Adesc") {
                listed.sort_by(|a, b| b["modified"].as_str().cmp(&a["modified"].as_str()));
            }
            client::response().json(paged(request, &listed))
        })
}

fn congressus_requests(http: &client::HttpFake) -> usize {
    http.recorded()
        .iter()
        .filter(|(request, _)| request.url().contains("api.congressus.nl"))
        .count()
}

/// Runs a night of one vereniging, the member sync and the invoice sync, and returns the requests
/// it cost.
async fn night(http: &client::HttpFake, vereniging: app::models::VerenigingId) -> laravel::Result<usize> {
    let before = congressus_requests(http);
    CongressusMemberSync::run(vereniging).await?;
    CongressusSync::run(vereniging).await?;

    Ok(congressus_requests(http) - before)
}

#[laravel::test]
async fn a_large_vereniging_stays_within_the_request_budget(app: Application) -> laravel::Result<()> {
    let modified = |day: &str| json!({ "modified": format!("{day}T10:00:00") });
    let invoices = Arc::new(Mutex::new(
        (1..=INVOICES)
            .map(|id| invoice(id, modified("2026-10-01")))
            .collect::<Vec<_>>(),
    ));
    let http = administration(&invoices);
    let (a, pen) = vereniging(&app, "A").await?;
    with_key(&app, a, &pen).await;

    let first = night(&http, a).await?;

    // The next night five invoices changed: the invoice sync reads one page of changes.
    app.travel(1.days());
    let today = laravel::now().timestamp().to_string();
    for invoice in invoices.lock().expect("the invoices").iter_mut().take(5) {
        invoice["modified"] = json!(today);
    }
    let changed = night(&http, a).await?;

    // A week on, the sweep reads every invoice again.
    app.travel(7.days());
    let sweep = night(&http, a).await?;

    let before = congressus_requests(&http);
    CongressusMemberChange::run(a, 42).await?;
    let webhook = congressus_requests(&http) - before;

    eprintln!(
        "requests: first night {first}, a night of changes {changed}, the weekly sweep {sweep}, a member webhook {webhook}"
    );
    assert!(first <= NIGHT_BUDGET, "the first night cost {first}");
    assert!(changed <= NIGHT_BUDGET, "a night of changes cost {changed}");
    assert!(sweep <= NIGHT_BUDGET, "the weekly sweep cost {sweep}");
    assert!(changed < sweep);
    assert_eq!(webhook, 1);

    Ok(())
}

/// The source files that may reach the Congressus API: besides the client, the two syncs, and the
/// key's own check when it is saved or removed.
const MAY_CALL: [&str; 3] = [
    "src/models/congressus_invoice.rs",
    "src/models/congressus_key.rs",
    "src/models/congressus_member_sync.rs",
];

fn sources(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            sources(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }

    Ok(())
}

// NOTE: #1054: no page render and no feature but the syncs call Congressus; a new call site fails
// here until it is a sync's.
#[test]
fn only_the_syncs_call_congressus() -> std::io::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    sources(&root.join("src"), &mut found)?;
    let mut calling = Vec::new();
    for path in found {
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if relative.starts_with("src/congressus/") {
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        if text.contains(".api().await") || text.contains("Congressus::new(") {
            calling.push(relative);
        }
    }
    calling.sort();

    assert_eq!(calling, MAY_CALL);

    Ok(())
}
