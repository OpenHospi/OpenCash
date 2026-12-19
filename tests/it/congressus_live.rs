// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Live checks against a Congressus demo administration, through the client code the app uses.
//! They are ignored by default and run with `scripts/dev/live-checks.sh congressus`; each skips
//! without its key. The demo holds synthetic data only: the checks add synthetic members and a
//! group with memberships where it has none, and print field names, never values.

use app::congressus::invoices::SaleInvoice;
use app::congressus::members::Selection;
use app::congressus::{Congressus, CongressusError, send};
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use super::live;

/// The marker in every name the checks create, so a second run finds them.
const SYNTHETIC: &str = "OpenCashSynthetisch";

fn api() -> Option<Congressus> {
    live::required(&live::keys().congressus_test_api_key, "CONGRESSUS_TEST_API_KEY")
        .map(|key| Congressus::new(key.to_owned()))
}

/// Sends `request` and returns the JSON it answers.
async fn json(request: laravel::http::client::PendingRequest) -> Result<Value, CongressusError> {
    let answer = send(request).await?;

    serde_json::from_str(&answer.text()).map_err(|_| CongressusError::Unreadable)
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
    let statuses = json(api.api().get("/member-statuses")).await?;
    let status = first(&statuses)
        .and_then(|status| status["id"].as_i64())
        .or_abort(424)?;
    let mut members = Vec::new();
    let listed = json(
        api.api()
            .get("/members")
            .query(&[("status_id", status.to_string()), ("page_size", "100".to_owned())]),
    )
    .await?;
    for member in listed["data"].as_array().into_iter().flatten() {
        if member["primary_last_name_main"] == SYNTHETIC {
            members.extend(member["id"].as_i64());
        }
    }
    for (n, (first_name, nobility, secondary)) in [
        ("Anna", None, Some(("jkvr.", "de", "Graaf"))),
        ("Bram", Some("jhr."), None),
        ("Cas", None, None),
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
        if let Some((title, prefix, main)) = secondary {
            body["secondary_nobility_title"] = json!(title);
            body["secondary_last_name_prefix"] = json!(prefix);
            body["secondary_last_name_main"] = json!(main);
        }
        let created = json(api.api().post("/members").json(body)).await?;
        shape("a created member", &created);
        members.extend(created["id"].as_i64());
    }

    let groups = json(api.api().get("/groups").query([("page_size", "100")])).await?;
    let found = groups["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|group| group["name"] == SYNTHETIC)
        .and_then(|group| group["id"].as_i64());
    let group = match found {
        Some(group) => group,
        None => {
            let folders = json(api.api().get("/group-folders").query([("page_size", "100")])).await?;
            let folder = match folders["data"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|folder| folder["name"] == SYNTHETIC)
                .and_then(|folder| folder["id"].as_i64())
            {
                Some(folder) => folder,
                None => {
                    let created = json(
                        api.api()
                            .post("/group-folders")
                            .json(json!({ "name": SYNTHETIC, "slug": "opencash-synthetisch" })),
                    )
                    .await?;
                    shape("a created group folder", &created);
                    created["id"].as_i64().or_abort(424)?
                }
            };
            let created = json(api.api().post("/groups").json(json!({
                "folder_id": folder,
                "name": SYNTHETIC,
                "slug": "opencash-synthetisch-bestuur",
                "start": "2026-09-01",
            })))
            .await?;
            shape("a created group", &created);
            let group = created["id"].as_i64().or_abort(424)?;
            let functions = ["Voorzitter", "Penningmeester", "Secretaris"];
            for (index, (member, function)) in members.iter().zip(functions).enumerate() {
                let end = (index == 2).then_some("2026-11-30");
                let created = json(api.api().post("/groups/memberships").json(json!({
                    "group_id": group,
                    "member_id": member,
                    "start": "2026-09-01",
                    "end": end,
                    "function": function,
                })))
                .await?;
                shape("a created group membership", &created);
            }
            group
        }
    };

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
    let refused = Congressus::new("SyntheticNeverIssued".to_owned()).check().await;
    eprintln!("an unknown key answers: {refused:?}");
    assert!(matches!(refused, Err(CongressusError::Refused(_))));

    Ok(())
}

// NOTE: Congressus API v30 OpenAPI, schema `Member` and `GET /v30/members`: the invitation list and
// the name with its nobility titles (#858) read as the fakes play them.
#[laravel::test]
#[ignore = "live Congressus demo; run with scripts/dev/live-checks.sh congressus"]
async fn congressus_live_lists_members_as_the_fakes_do(_app: Application) -> laravel::Result<()> {
    let Some(api) = api() else {
        return Ok(());
    };
    let (status, _, ids) = seeded(&api).await?;
    let statuses = api.member_statuses().await?;
    let filters = api.member_filters().await?;
    eprintln!("statuses: {}, filters: {}", statuses.items.len(), filters.items.len());
    shape("a member", &json(api.api().get(format!("/members/{}", ids[0]))).await?);
    shape(
        "a member status",
        first(&json(api.api().get("/member-statuses")).await?).unwrap_or(&Value::Null),
    );

    let listed = api.members(Selection::Status(status)).await?;
    let mine: Vec<_> = listed.items.iter().filter(|member| ids.contains(&member.id)).collect();
    assert_eq!(mine.len(), ids.len(), "every synthetic member is listed");
    let names: Vec<String> = mine.iter().map(|member| member.name.clone()).collect();
    assert!(names.contains(&format!("Anna {SYNTHETIC} jkvr. de Graaf")), "{names:?}");
    assert!(names.contains(&format!("Bram jhr. {SYNTHETIC}")), "{names:?}");
    assert_eq!(api.member(ids[2]).await?.name, format!("Cas {SYNTHETIC}"));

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
        first(&json(api.api().get("/groups").query([("page_size", "1")])).await?).unwrap_or(&Value::Null),
    );
    shape(
        "a group folder",
        first(&json(api.api().get("/group-folders").query([("page_size", "1")])).await?).unwrap_or(&Value::Null),
    );
    shape(
        "a group membership",
        first(
            &json(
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
    assert!(api.groups(None).await?.items.iter().any(|source| source.id == group));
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
            .any(|membership| membership.has_function("penningmeester"))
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
    let from = Date::new(2026, 1, 1)?;
    let to = Date::new(2027, 12, 31)?;
    let page = api.sale_invoices(from, to, 1).await?;
    eprintln!("sale invoices on the first page: {}", page.data.len());
    if let Some(raw) = page.data.first() {
        shape("a sale invoice", &serde_json::from_str(raw.get())?);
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
