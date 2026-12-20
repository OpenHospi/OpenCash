// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Live checks against a Congressus demo administration, through the client code the app uses.
//! They are ignored by default and run with `scripts/dev/live-checks.sh congressus`; each skips
//! without its key. The demo holds synthetic data only: the checks add synthetic members and a
//! group with memberships where it has none, and print field names, never values.

use app::congressus::invoices::{Order, SaleInvoice};
use app::congressus::{Congressus, CongressusError};
use app::models::VerenigingId;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use super::live;

/// The marker in every name the checks create, so a second run finds them.
const SYNTHETIC: &str = "OpenCashSynthetisch";

fn api() -> Option<Congressus> {
    live::required(&live::keys().congressus_test_api_key, "CONGRESSUS_TEST_API_KEY")
        .map(|key| Congressus::new(VerenigingId::from(1), key.to_owned()))
}

/// Sends `request` and returns the JSON it answers.
async fn json(api: &Congressus, request: laravel::http::client::PendingRequest) -> Result<Value, CongressusError> {
    let answer = api.send(request).await?;

    serde_json::from_str(&answer.text()).map_err(|_| CongressusError::Unreadable)
}

/// Makes sure the demo holds one sent sale invoice for `member` of a synthetic product, found again
/// by its reference.
async fn invoiced(api: &Congressus, member: i64) -> laravel::Result<()> {
    let reference = "opencash-synthetisch";
    let listed = json(
        api,
        api.api()
            .get("/sale-invoices")
            .query([("member_id", member.to_string()), ("page_size", "100".to_owned())]),
    )
    .await?;
    if listed["data"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|invoice| invoice["invoice_reference"] == reference)
    {
        return Ok(());
    }
    let folders = json(api, api.api().get("/product-folders").query([("page_size", "100")])).await?;
    let folder = match folders["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|folder| folder["name"] == SYNTHETIC)
        .and_then(|folder| folder["id"].as_i64())
    {
        Some(folder) => folder,
        None => {
            let body = json!({ "name": SYNTHETIC, "slug": "opencash-synthetisch" });
            created(api, "a created product folder", "/product-folders", body).await?["id"]
                .as_i64()
                .or_abort(424)?
        }
    };
    let product = created(
        api,
        "a created product",
        "/products",
        json!({ "folder_id": folder, "name": format!("{SYNTHETIC} contributie"), "price": 25.5 }),
    )
    .await?;
    let offer = product["product_offer_id"].as_i64().or_abort(424)?;
    let invoice = created(
        api,
        "a created sale invoice",
        "/sale-invoices",
        json!({
            "member_id": member,
            "invoice_reference": reference,
            "items": [{ "product_offer_id": offer, "quantity": 2 }],
        }),
    )
    .await?;
    let id = invoice["id"].as_i64().or_abort(424)?;
    api.send(api.api().post(format!("/sale-invoices/{id}/send")).json(json!({})))
        .await?;

    Ok(())
}

/// Posts `body` to `path` to seed the demo, and on a refusal stops with the demo's answer, which
/// holds only the synthetic data the check sent.
async fn created(api: &Congressus, what: &str, path: &str, body: Value) -> laravel::Result<Value> {
    let response = api.api().post(path).json(body).await?;
    assert!(
        response.successful(),
        "POST {path} answered {}: {}",
        response.status(),
        response.text()
    );
    let created: Value = serde_json::from_str(&response.text())?;
    shape(what, &created);

    Ok(created)
}

/// Prints the fields of `value` with their JSON types, so a run shows the shape and no data.
fn shape(what: &str, value: &Value) {
    let fields: Vec<String> = value
        .as_object()
        .map(|object| {
            object
                .iter()
                .map(|(name, field)| {
                    let kind = match field {
                        Value::Null => "null",
                        Value::Bool(_) => "bool",
                        Value::Number(_) => "number",
                        Value::String(_) => "string",
                        Value::Array(_) => "array",
                        Value::Object(_) => "object",
                    };
                    format!("{name}:{kind}")
                })
                .collect()
        })
        .unwrap_or_default();
    eprintln!("shape of {what}: {}", fields.join(", "));
}

fn first(page: &Value) -> Option<&Value> {
    page["data"].as_array().and_then(|data| data.first())
}

fn today() -> Date {
    laravel::now().date()
}

/// Makes sure the demo holds three synthetic members, a group with their memberships (one ended)
/// and returns the member status, the group's id and the members' ids.
async fn seeded(api: &Congressus) -> laravel::Result<(i64, i64, Vec<i64>)> {
    let statuses = json(api, api.api().get("/member-statuses")).await?;
    let status = first(&statuses)
        .and_then(|status| status["id"].as_i64())
        .or_abort(424)?;
    let mut members = Vec::new();
    let listed = json(
        api,
        api.api()
            .get("/members")
            .query(&[("status_id", status.to_string()), ("page_size", "100".to_owned())]),
    )
    .await?;
    let additional = json!({
        "additional_nobility_title": "jkvr.",
        "additional_last_name_prefix": "de",
        "additional_last_name_main": "Graaf",
    });
    for member in listed["data"].as_array().into_iter().flatten() {
        if member["primary_last_name_main"] != SYNTHETIC {
            continue;
        }
        let id = member["id"].as_i64().or_abort(424)?;
        // An Anna seeded before #1010 holds a secondary last name; she gets the additional one.
        if member["first_name"] == "Anna" && member["additional_last_name_main"].is_null() {
            api.send(api.api().put(format!("/members/{id}")).json(additional.clone()))
                .await?;
        }
        members.push(id);
    }
    for (n, (first_name, nobility, with_additional)) in [
        ("Anna", None, true),
        ("Bram", Some("jhr."), false),
        ("Cas", None, false),
    ]
    .into_iter()
    .enumerate()
    .skip(members.len())
    {
        let mut body = json!({
            "status_id": status,
            "username": format!("opencash-synthetisch-{n}"),
            "first_name": first_name,
            "primary_last_name_main": SYNTHETIC,
            "email": format!("{}@example.org", first_name.to_lowercase()),
        });
        if let Some(title) = nobility {
            body["nobility_title"] = json!(title);
        }
        if let (true, Some(body), Some(additional)) = (with_additional, body.as_object_mut(), additional.as_object()) {
            body.extend(additional.clone());
        }
        let created = created(api, "a created member", "/members", body).await?;
        members.extend(created["id"].as_i64());
    }

    let groups = json(api, api.api().get("/groups").query([("page_size", "100")])).await?;
    let found = groups["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|group| group["name"] == SYNTHETIC)
        .and_then(|group| group["id"].as_i64());
    let group = match found {
        Some(group) => group,
        None => {
            let folders = json(api, api.api().get("/group-folders").query([("page_size", "100")])).await?;
            let folder = match folders["data"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|folder| folder["name"] == SYNTHETIC)
                .and_then(|folder| folder["id"].as_i64())
            {
                Some(folder) => folder,
                None => {
                    let body = json!({ "name": SYNTHETIC, "slug": "opencash-synthetisch" });
                    created(api, "a created group folder", "/group-folders", body).await?["id"]
                        .as_i64()
                        .or_abort(424)?
                }
            };
            let body = json!({
                "folder_id": folder,
                "name": SYNTHETIC,
                "slug": "opencash-synthetisch-bestuur",
                "start": "2026-09-01",
            });
            created(api, "a created group", "/groups", body).await?["id"]
                .as_i64()
                .or_abort(424)?
        }
    };
    let listed = json(
        api,
        api.api()
            .get("/groups/memberships")
            .query([("group_id", group.to_string())]),
    )
    .await?;
    let seated: Vec<i64> = listed["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|membership| membership["member_id"].as_i64())
        .collect();
    let functions = ["Voorzitter", "Penningmeester", "Secretaris"];
    for (index, (member, function)) in members.iter().zip(functions).enumerate() {
        if seated.contains(member) {
            continue;
        }
        let mut body = json!({
            "group_id": group,
            "member_id": member,
            "start": "2026-09-01",
            "function": function,
        });
        if index == 2 {
            body["end"] = json!("2026-11-30");
        }
        created(api, "a created group membership", "/groups/memberships", body).await?;
    }

    Ok((status, group, members))
}

// NOTE: Congressus API v30 OpenAPI, "Authentication": the key the penningmeester saves is checked
// with the call the sale invoice sync makes first.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_accepts_the_demo_key(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    api.check().await?;
    let refused = Congressus::new(VerenigingId::from(1), "SyntheticNeverIssued".to_owned())
        .check()
        .await;
    eprintln!("an unknown key answers: {refused:?}");
    assert!(matches!(refused, Err(CongressusError::Refused(_))));

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, schema `Member` and `GET /v30/members`: the member list and the
// name with its nobility titles (#858, #1010) read as the fakes play them.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_lists_members_as_the_fakes_do(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let (status, _, ids) = seeded(&api).await?;
    let statuses = api.member_statuses().await?;
    eprintln!("statuses: {}", statuses.items.len());
    shape(
        "a member",
        &json(&api, api.api().get(format!("/members/{}", ids[0]))).await?,
    );
    shape(
        "a member status",
        first(&json(&api, api.api().get("/member-statuses")).await?).unwrap_or(&Value::Null),
    );

    let listed = api.members(&[status]).await?;
    let mine: Vec<_> = listed.items.iter().filter(|member| ids.contains(&member.id)).collect();
    assert_eq!(mine.len(), ids.len(), "every synthetic member is listed");
    let names: Vec<String> = mine.iter().map(|member| member.name.clone()).collect();
    assert!(names.contains(&format!("Anna {SYNTHETIC} jkvr. de Graaf")), "{names:?}");
    assert!(names.contains(&format!("Bram jhr. {SYNTHETIC}")), "{names:?}");
    assert_eq!(api.member(ids[2]).await?.name, format!("Cas {SYNTHETIC}"));
    // NOTE: #995: the default selection leaves out archived and deceased statuses.
    let default = app::models::congressus_member_sync::default_statuses(&api).await?;
    let current: Vec<i64> = statuses
        .items
        .iter()
        .filter(|status| !status.archived && !status.deceased)
        .map(|status| status.id)
        .collect();
    assert_eq!(default, current);
    // NOTE: #1054: a member webhook judges one member by the flags of its own membership status,
    // which must agree with the status list the full sync reads.
    let one = api.member(ids[0]).await?;
    let membership = one.status.expect("the member's status");
    let listed = statuses
        .items
        .iter()
        .find(|status| status.id == membership.status_id)
        .expect("the member's status is listed");
    assert_eq!(
        (membership.archived, membership.deceased),
        (listed.archived, listed.deceased)
    );
    assert!(!one.deleted);

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, `GET /v30/groups`, `/v30/group-folders` and
// `/v30/groups/memberships`: the dates and functions the role proposals read (#56).
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_reads_groups_and_memberships_as_the_fakes_do(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let (_, group, ids) = seeded(&api).await?;
    shape(
        "a group",
        first(&json(&api, api.api().get("/groups").query([("page_size", "1")])).await?).unwrap_or(&Value::Null),
    );
    shape(
        "a group folder",
        first(&json(&api, api.api().get("/group-folders").query([("page_size", "1")])).await?).unwrap_or(&Value::Null),
    );
    shape(
        "a group membership",
        first(
            &json(
                &api,
                api.api()
                    .get("/groups/memberships")
                    .query(&[("group_id", group.to_string())]),
            )
            .await?,
        )
        .unwrap_or(&Value::Null),
    );

    assert!(
        api.group_folders()
            .await?
            .items
            .iter()
            .any(|folder| folder.name.contains(SYNTHETIC))
    );
    assert!(api.groups(&[]).await?.items.iter().any(|source| source.id == group));
    let memberships = api.group_memberships(&[group]).await?.items;
    let running: Vec<i64> = memberships
        .iter()
        .filter(|membership| membership.runs_on(today()))
        .map(|membership| membership.member_id)
        .collect();
    assert!(memberships.iter().all(|membership| ids.contains(&membership.member_id)));
    assert!(running.contains(&ids[0]) && running.contains(&ids[1]));
    assert!(!running.contains(&ids[2]), "the membership that ended on 30 November");
    assert!(
        memberships
            .iter()
            .any(|membership| membership.has_function(&["penningmeester".to_owned()]))
    );

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, `GET /v30/sale-invoices` and schema `SaleInvoice`: every
// amount reads exactly (#697), and none is refused.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_reads_every_sale_invoice(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let (_, _, ids) = seeded(&api).await?;
    invoiced(&api, ids[0]).await?;
    let from = Date::new(2026, 1, 1)?;
    let to = Date::new(2027, 12, 31)?;
    let page = api.sale_invoices(from, to, Order::All, 1).await?;
    eprintln!("sale invoices on the first page: {}", page.data.len());
    if let Some(raw) = page.data.first() {
        let invoice: Value = serde_json::from_str(raw.get())?;
        shape("a sale invoice", &invoice);
        if let Some(item) = invoice["items"].as_array().and_then(|items| items.first()) {
            shape("a sale invoice item", item);
            eprintln!("vat_percentage of the synthetic item: {}", item["vat_percentage"]);
        }
    }
    for raw in &page.data {
        if let Err(refused) = SaleInvoice::read(raw) {
            panic!(
                "invoice {:?} refused on {}: {}",
                refused.id, refused.field, refused.problem
            );
        }
    }

    Ok(())
}

/// Prints the paths of the fields of `value` that hold `needle`, as text or as a number.
fn paths_of(value: &Value, needle: &str, path: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            for (name, field) in object {
                paths_of(field, needle, &format!("{path}.{name}"), found);
            }
        }
        Value::Array(items) => {
            for item in items {
                paths_of(item, needle, &format!("{path}[]"), found);
            }
        }
        Value::String(text) if text == needle => found.push(path.to_owned()),
        Value::Number(number) if number.to_string() == needle => found.push(path.to_owned()),
        _ => {}
    }
}

// NOTE: Congressus API v30 OpenAPI, `GET /v30/members/{obj_id}`: the check names the field that
// holds a value seen in Congressus Manager (`CONGRESSUS_TEST_FIND`), never another value.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_names_the_field_of_a_manager_value(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let Ok(needle) = std::env::var("CONGRESSUS_TEST_FIND") else {
        eprintln!("skipped: CONGRESSUS_TEST_FIND is not set");
        return Ok(());
    };
    let statuses = json(&api, api.api().get("/member-statuses")).await?;
    let mut found = Vec::new();
    for status in statuses["data"].as_array().into_iter().flatten() {
        let Some(status) = status["id"].as_i64() else {
            continue;
        };
        let listed = json(
            &api,
            api.api()
                .get("/members")
                .query(&[("status_id", status.to_string()), ("page_size", "100".to_owned())]),
        )
        .await?;
        for member in listed["data"].as_array().into_iter().flatten() {
            if let Some(id) = member["id"].as_i64() {
                let full = json(&api, api.api().get(format!("/members/{id}"))).await?;
                paths_of(&full, &needle, "member", &mut found);
            }
        }
    }
    eprintln!("fields holding the value: {found:?}");

    Ok(())
}

/// The callback the demo's OIDC app registers; the check listens on it for the one answer.
const CALLBACK_PORT: u16 = 8766;

/// Waits for the issuer to send the browser back to the callback, answers it and returns its
/// query.
fn callback(listener: &std::net::TcpListener) -> std::io::Result<String> {
    use std::io::{BufRead, BufReader, Write};

    loop {
        let (stream, _) = listener.accept()?;
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line)?;
        let target = line.split_whitespace().nth(1).unwrap_or_default().to_owned();
        let mut writer = &stream;
        writer.write_all(
            b"HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\nconnection: close\r\n\r\nOpenCash live check: done\n",
        )?;
        if let Some(query) = target.strip_prefix("/sign-in/issuer/callback?") {
            return Ok(query.to_owned());
        }
    }
}

/// Returns the names of the claims of a compact JWT's payload, without their values.
fn claim_names(jwt: &str) -> Vec<String> {
    use base64::Engine;

    let payload = jwt.split('.').nth(1).unwrap_or_default();
    let claims: Value = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut names: Vec<String> = claims
        .as_object()
        .map(|claims| claims.keys().cloned().collect())
        .unwrap_or_default();
    names.sort_unstable();
    names
}

// NOTE: OIDC Core 1.0 section 3.1 (code flow) and section 2 (`sub`, unique and never reassigned
// within the issuer); #995 links a Congressus sign-in to the synced member through it.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_signs_in_through_the_demo_issuer(_app: Application) -> laravel::Result<()> {
    let keys = live::keys();
    let Some(api) = api() else {
        return Ok(());
    };
    let (Some(issuer), Some(client_id), Some(secret)) = (
        live::required(&keys.congressus_test_issuer, "CONGRESSUS_TEST_ISSUER"),
        live::required(&keys.congressus_test_oidc_client_id, "CONGRESSUS_TEST_OIDC_CLIENT_ID"),
        live::required(
            &keys.congressus_test_oidc_client_secret,
            "CONGRESSUS_TEST_OIDC_CLIENT_SECRET",
        ),
    ) else {
        return Ok(());
    };
    let (Some(username), Some(password)) = (
        live::required(&keys.congressus_test_member_username, "CONGRESSUS_TEST_MEMBER_USERNAME"),
        live::required(&keys.congressus_test_member_password, "CONGRESSUS_TEST_MEMBER_PASSWORD"),
    ) else {
        return Ok(());
    };
    let discovery = app::oidc::discover(issuer).await?;
    let redirect_uri = format!("http://localhost:{CALLBACK_PORT}/sign-in/issuer/callback");
    let client = app::oidc::Client {
        id: client_id,
        redirect_uri: &redirect_uri,
    };
    let binding = app::oidc::Binding::new();
    let url = app::oidc::authorization_url(
        &discovery.authorization_endpoint,
        &client,
        "openid email profile",
        &binding,
        false,
    )?;
    let listener = std::net::TcpListener::bind(("127.0.0.1", CALLBACK_PORT))?;
    let waiting = std::thread::spawn(move || callback(&listener));
    let driver = std::process::Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/scripts/dev/congressus-sign-in.mjs"
        ))
        .env("CONGRESSUS_SIGN_IN_URL", &url)
        .env("CONGRESSUS_SIGN_IN_USERNAME", username)
        .env("CONGRESSUS_SIGN_IN_PASSWORD", password)
        .env("CONGRESSUS_SIGN_IN_REDIRECT", &redirect_uri)
        .status()?;
    assert!(driver.success(), "the browser did not finish the sign-in");
    let query = waiting.join().expect("the callback listener")?;
    let pairs: std::collections::HashMap<String, String> =
        url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    assert_eq!(pairs.get("state"), Some(&binding.state), "the state came back");
    let Some(code) = pairs.get("code") else {
        let mut names: Vec<&String> = pairs.keys().collect();
        names.sort_unstable();
        panic!(
            "no code; the answer holds {names:?}, error {:?}: {:?}",
            pairs.get("error"),
            pairs.get("error_description")
        );
    };

    let tokens = app::oidc::exchange(&discovery.token_endpoint, &client, secret, code, &binding.verifier).await?;
    eprintln!("ID token claims: {:?}", claim_names(&tokens.id_token));
    let expected = app::oidc::Expected {
        issuer: &discovery.issuer,
        client_id,
        nonce: &binding.nonce,
        algorithms: &discovery.algorithms,
        now: laravel::now().timestamp().as_second(),
        reauthenticated_after: None,
    };
    let token = app::oidc::verify(&discovery.jwks_uri, &tokens.id_token, &expected).await?;
    eprintln!("amr: {:?}", token.amr);

    let id: i64 = token.subject.parse().expect("a numeric sub");
    let member = json(&api, api.api().get(format!("/members/{id}"))).await?;
    eprintln!("sub names an API member: {}", member["id"].as_i64() == Some(id));
    let mut found = Vec::new();
    paths_of(&member, username, "member", &mut found);
    eprintln!("member fields holding the login name: {found:?}");
    assert_eq!(token.subject, id.to_string(), "the sub is the Congressus member id");

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, schema `Member`: `last_name` joins the primary and the
// additional last name; OpenCash builds the name the same way (#1010), checked on synthetic data.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_renders_the_name_parts(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let (status, _, _) = seeded(&api).await?;
    let username = "opencash-synthetisch-namen";
    let listed = json(&api, api.api().get("/members").query([("username", username)])).await?;
    let id = match first(&listed).and_then(|member| member["id"].as_i64()) {
        Some(id) => id,
        None => created(
            &api,
            "a created member",
            "/members",
            json!({
                "status_id": status,
                "username": username,
                "first_name": "Dirk",
                "nobility_title": "jhr.",
                "primary_last_name_prefix": "van",
                "primary_last_name_main": SYNTHETIC,
                "secondary_nobility_title": "jkvr.",
                "secondary_last_name_prefix": "de",
                "secondary_last_name_main": "Tweede",
                "additional_nobility_title": "bar.",
                "additional_last_name_prefix": "ter",
                "additional_last_name_main": "Derde",
            }),
        )
        .await?["id"]
            .as_i64()
            .or_abort(424)?,
    };
    let member = json(&api, api.api().get(format!("/members/{id}"))).await?;
    for field in [
        "nobility_title",
        "primary_last_name",
        "secondary_nobility_title",
        "secondary_last_name",
        "additional_nobility_title",
        "additional_last_name_prefix",
        "additional_last_name_main",
        "last_name",
        "last_name_display",
        "search_name",
    ] {
        eprintln!("{field}: {}", member[field]);
    }
    assert_eq!(
        api.member(id).await?.name,
        format!("Dirk jhr. van {SYNTHETIC} bar. ter Derde"),
        "the primary and the additional last name, each after its title; the secondary one is a name of its own"
    );

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, `MemberStatusWithFieldSettings.membership_fee_product_offer` and
// `SaleInvoice.contribution_start`/`contribution_end`: the fee of a status and the period an
// invoice of contributie covers (#1026). Congressus refuses to set a fee through the API (a 500,
// on #60), so a fee is set in Congressus Manager.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_shows_the_fee_of_a_member_status(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let statuses = json(&api, api.api().get("/member-statuses")).await?;
    for status in statuses["data"].as_array().into_iter().flatten() {
        let id = status["id"].as_i64().or_abort(424)?;
        let full = json(&api, api.api().get(format!("/member-statuses/{id}"))).await?;
        shape("a member status with its settings", &full);
        eprintln!(
            "status {id}: fee offer {}, registration offer {}",
            full["membership_fee_product_offer"], full["registration_product_offer"]
        );
    }
    let invoices = json(&api, api.api().get("/sale-invoices").query([("page_size", "100")])).await?;
    for invoice in invoices["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|invoice| invoice["invoice_type"] == "contribution")
    {
        eprintln!(
            "contributie invoice: date {}, start {}, end {}, price {}",
            invoice["invoice_date"],
            invoice["contribution_start"],
            invoice["contribution_end"],
            invoice["price_inclusive_vat"]
        );
    }

    Ok(())
}

/// Whether `items` hold `modified` and come newest first, as `order=modified:desc` asks.
fn newest_first(items: &[Value]) -> (bool, bool) {
    let modified: Vec<&str> = items.iter().filter_map(|item| item["modified"].as_str()).collect();
    let present = !items.is_empty() && modified.len() == items.len();

    (present, present && modified.windows(2).all(|pair| pair[0] >= pair[1]))
}

// NOTE: Congressus API v30, "Rate limiting" (the X-RateLimit headers) and the `order` parameter of
// `GET /members` and `GET /sale-invoices`: #1054 reads changes newest first by `modified`.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_orders_by_modified_and_reports_the_window(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else { return Ok(()) };
    for path in ["/members", "/sale-invoices"] {
        let answer = api
            .send(
                api.api()
                    .get(path)
                    .query([("order", "modified:desc"), ("page_size", "20")]),
            )
            .await?;
        let page: Value = serde_json::from_str(&answer.text()).map_err(|_| CongressusError::Unreadable)?;
        let items = page["data"].as_array().cloned().unwrap_or_default();
        let (present, ordered) = newest_first(&items);
        println!(
            "{path}: {} items, modified on each: {present}, newest first: {ordered}, limit {:?}, remaining {:?}, reset present {}",
            items.len(),
            answer.header("x-ratelimit-limit"),
            answer.header("x-ratelimit-remaining"),
            answer.header("x-ratelimit-reset").is_some(),
        );
    }

    Ok(())
}

// NOTE: #995 (owner, 2026-12-19): the member sync reads the demo's members of every status that
// is neither archived nor deceased and keeps each as a relatie, found again by the member id.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_syncs_the_members_as_relaties(app: Application) -> laravel::Result<()> {
    let Some(key) = live::required(&live::keys().congressus_test_api_key, "CONGRESSUS_TEST_API_KEY") else {
        return Ok(());
    };
    let Some(api) = api() else {
        return Ok(());
    };
    let (_, _, ids) = seeded(&api).await?;
    let (vereniging, pen) = crate::verenigingen::vereniging(&app, "Live").await?;
    crate::roles::as_user(
        app.post("/integrations/congressus").json(json!({ "key": key })),
        vereniging,
        &pen,
    )
    .await
    .assert_redirect_to("/settings/koppelingen/congressus");

    app::models::CongressusMemberSync::run(vereniging).await?;

    let kept = vereniging
        .scope(async || {
            let mut kept = Vec::new();
            for &id in &ids {
                if let Some(relatie) = app::models::Relatie::for_member(vereniging, id).await? {
                    kept.push(relatie.decrypt_name().await?);
                }
            }
            Ok(kept)
        })
        .await?;
    eprintln!("synced relaties of the synthetic members: {}", kept.len());
    assert_eq!(kept.len(), ids.len(), "every synthetic member is a relatie");
    assert!(kept.iter().all(|name| name.contains(SYNTHETIC)));

    Ok(())
}

/// Whether `text` holds `reference` as a whole word, so a short id does not match inside another.
fn names(text: &str, reference: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .any(|word| word == reference)
}

// NOTE: #1029: Congressus API v30 `SaleInvoicePayment` names no Mollie payment, so the check looks
// for an invoice number or id in the Mollie test payments' description and metadata (Mollie
// OpenAPI, `list-payments`); it prints counts and field names, never a value.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_shows_whether_a_mollie_payment_names_its_invoice(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let mut methods = std::collections::BTreeMap::<String, usize>::new();
    let mut references = std::collections::HashSet::new();
    let (from, to) = (Date::new(2020, 1, 1)?, Date::new(2027, 12, 31)?);
    for number in 1..=20 {
        let page = api.sale_invoices(from, to, Order::All, number).await?;
        for raw in &page.data {
            let invoice: Value = serde_json::from_str(raw.get())?;
            if let Some(reference) = invoice["invoice_number"].as_str() {
                references.insert(reference.to_owned());
            }
            if let Some(id) = invoice["id"].as_i64() {
                references.insert(id.to_string());
            }
            for payment in invoice["payments"].as_array().into_iter().flatten() {
                let method = format!("{} / {}", payment["payment_method"], payment["payment_type"]);
                *methods.entry(method).or_default() += 1;
            }
        }
        if !page.has_next {
            break;
        }
    }
    eprintln!("invoice numbers and ids read: {}", references.len());
    eprintln!("invoice payments by payment_method / payment_type: {methods:?}");

    let Some(key) = live::required(&live::keys().mollie_test_api_key, "MOLLIE_TEST_API_KEY") else {
        return Ok(());
    };
    let access = app::mollie::Access::test_api_key(key.to_owned())
        .expect("MOLLIE_TEST_API_KEY is no test-mode key (test_); no request was made");
    let listed: Value = app::mollie::json(access.api().get("/payments").query([("limit", "250")]), "payments").await?;
    let payments = listed["_embedded"]["payments"].as_array().cloned().unwrap_or_default();
    let mut with_metadata = 0;
    let mut metadata_fields = std::collections::BTreeSet::new();
    let mut naming = 0;
    for payment in &payments {
        let metadata = &payment["metadata"];
        if !metadata.is_null() {
            with_metadata += 1;
            if let Some(fields) = metadata.as_object() {
                metadata_fields.extend(fields.keys().cloned());
            }
        }
        let text = format!("{} {}", payment["description"].as_str().unwrap_or_default(), metadata);
        if references.iter().any(|reference| names(&text, reference)) {
            naming += 1;
        }
    }
    eprintln!(
        "mollie test payments: {}, with metadata: {with_metadata}, metadata fields: {metadata_fields:?}, naming a Congressus invoice: {naming}",
        payments.len()
    );

    Ok(())
}
