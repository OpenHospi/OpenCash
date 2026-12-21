// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::{BTreeMap, HashMap};

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::kvk::extract::Outcome;
use crate::models::Locale;
use crate::models::decision::{DecisionKind, DecisionNotice};
use crate::models::report;
use crate::models::{
    BankLine, Begroting, Boekjaar, BoekjaarId, Boekjaren, BtwStatus, BudgetWarning, BudgetWarnings, Concept,
    Declaratie, DeclaratiePolicy, DeclaratieStatus, Document, JournalEntry, JournalEntryId, Kostenplaats, KvkExtract,
    KvkExtractPolicy, LedgerPolicy, PontoConsent, RecurringBooking, RoleKind, RolePolicy, StartItem, StartPolicy,
    TakeoverPolicy, TakeoverRequest, User, Vereniging, VerenigingLogo, VerenigingStatus, today,
};
use opencash_money::Cents;

/// How many of the last entries the overview lists.
const LATEST: u64 = 5;

/// Picks the boekjaar the overview shows, without one the boekjaar that holds today.
#[laravel::query]
pub struct HomeQuery {
    boekjaar: Option<BoekjaarId>,
}

/// Shows the overview of the signed-in user for the chosen boekjaar. Whoever reads the books gets
/// its figures, the commissies, the last entries and, when they book, their work waiting; the
/// kascommissie gets the saldibalans beside the boekjaar before and the contributie; a member
/// without a role gets none of the books, only the own open declaraties.
#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<HomeQuery>,
    request: Request,
) -> laravel::Result<Page> {
    let auditor = user
        .role()
        .await?
        .is_some_and(|role| role.kind == RoleKind::Kascommissie);
    let (mut ledger, mut kascommissie, mut declaraties) = (None, None, None);
    if auditor || user.can(LedgerPolicy::view, ()).await? {
        let years = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
        if auditor {
            kascommissie = Some(audit(years.shown(), Locale::of(&request)).await?);
        } else {
            ledger = Some(self::ledger(&user, years.shown()).await?);
        }
    } else {
        // A member without a role sees the own declaraties that are not paid or rejected yet.
        let open = Declaratie::own(&user)
            .await?
            .iter()
            .filter(|declaratie| {
                matches!(
                    declaratie.status,
                    DeclaratieStatus::Ingediend | DeclaratieStatus::Goedgekeurd
                )
            })
            .count();
        declaraties = Some(json!({ "open": open, "href": "/declaraties" }));
    }

    Ok(inertia::render(
        "Home",
        props! {
            aanDeSlag => start(&user).await?,
            kvkUittreksel => kvk_extract(&user).await?,
            overname => takeover(&user).await?,
            pontoConsent => PontoConsent::banner(&user).await?,
            ledger,
            kascommissie,
            declaraties,
        },
    ))
}

/// The card that asks a bestuurslid for the signed KvK extract of the number the team reviews, with
/// what the last check found when it did not pass.
async fn kvk_extract(user: &User) -> laravel::Result<Option<Value>> {
    if !user.can(KvkExtractPolicy::upload, ()).await? {
        return Ok(None);
    }
    // A passed extract that does not name its uploader asks a named bestuurder to upload it.
    // One that moves up was of a number asked for before, so the card asks afresh.
    let last = match KvkExtract::of(user.vereniging_id).await? {
        Some(extract) if extract.moves_up() => Value::Null,
        Some(extract) if extract.outcome == Outcome::Passed => json!("not_bestuurder"),
        Some(extract) => serde_json::to_value(extract.outcome)?,
        None => Value::Null,
    };

    Ok(Some(json!({ "outcome": last })))
}

/// The open takeover request a role holder may object to, with the applicant and the last moment
/// to object.
async fn takeover(user: &User) -> laravel::Result<Option<Value>> {
    if !user.can(TakeoverPolicy::object, ()).await? {
        return Ok(None);
    }
    let Some(request) = TakeoverRequest::open(user.vereniging_id).await? else {
        return Ok(None);
    };
    let until = request.objections_end()?;
    if request.approved_at.is_some() || laravel::now().timestamp() >= until {
        return Ok(None);
    }
    let applicant = request.applicant().await?.or_abort(500)?;

    Ok(Some(json!({
        "name": applicant.name,
        "boardRole": request.board_role,
        "requestedAt": request.requested_at,
        "until": until,
    })))
}

/// The "Aan de slag" list for the penningmeester and the aspirant-penningmeester, until every item
/// is done or skipped.
async fn start(user: &User) -> laravel::Result<Option<Value>> {
    if !user.can(StartPolicy::view, ()).await? {
        return Ok(None);
    }
    let steps = Vereniging::find_or_fail(user.vereniging_id)
        .await?
        .start_steps()
        .await?;
    if steps.iter().all(|step| step.done || step.skipped) {
        return Ok(None);
    }
    let items: Vec<Value> = steps
        .iter()
        .map(|step| {
            let href = match step.item {
                StartItem::Overstap | StartItem::Beginbalans => "/beginbalans",
                StartItem::Congressus => "/settings/sign-in",
                StartItem::Mollie => "/settings/koppelingen/mollie",
                StartItem::Bank => "/te-verwerken",
                StartItem::Bestuur => "/settings/users",
            };
            json!({ "item": step.item, "href": href, "done": step.done, "skipped": step.skipped })
        })
        .collect();

    Ok(Some(json!({
        "items": items,
        "canSkip": user.can(LedgerPolicy::configure, ()).await?,
    })))
}

/// The kascommissie's view: the saldibalans of the boekjaar beside the one before, and the
/// contributie booked, all read-only.
async fn audit(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Value> {
    let before = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(boekjaar.vereniging_id) & Boekjaar::ends_on.lt(boekjaar.starts_on))
        .order_by(Boekjaar::starts_on.desc())
        .first()
        .await?;
    let earlier = match &before {
        Some(before) => report::saldi(before, boekjaar).await?,
        None => Vec::new(),
    };
    let current = report::saldi(boekjaar, boekjaar).await?;
    // Every account with a saldo in either boekjaar, by number: its saldo now and the one before.
    let mut saldi: BTreeMap<&str, (&report::AccountSaldo, i64, i64)> = BTreeMap::new();
    for saldo in &earlier {
        saldi.insert(&saldo.number, (saldo, 0, saldo.cents.get()));
    }
    for saldo in &current {
        let row = saldi.entry(&saldo.number).or_insert((saldo, 0, 0));
        (row.0, row.1) = (saldo, saldo.cents.get());
    }
    let rows: Vec<_> = saldi
        .into_values()
        .map(|(saldo, cents, previous)| {
            json!({
                "id": saldo.account_id,
                "number": saldo.number,
                "name": match locale {
                    Locale::Nl => &saldo.name,
                    Locale::En => &saldo.name_en,
                },
                "kind": saldo.kind(),
                "debit": cents.max(0),
                "credit": (-cents).max(0),
                "previous": before.is_some().then_some(previous),
            })
        })
        .collect();
    let contributie = report::contributie(boekjaar).await?.map(|contributie| {
        json!({
            "cents": contributie.cents,
            "href": format!("/rapporten/grootboek/{}?boekjaar={}", contributie.account_id, boekjaar.id),
        })
    });

    Ok(json!({
        "previous": before.as_ref().map(Boekjaar::label),
        "contributie": contributie,
        "rows": rows,
    }))
}

/// The figures, the commissies, the last entries and the work waiting, all computed here.
async fn ledger(user: &User, boekjaar: &Boekjaar) -> laravel::Result<Value> {
    let vereniging = user.vereniging_id;
    let result = report::result(boekjaar).await?;
    let can_book = user.can(LedgerPolicy::book, ()).await?;
    let mut todo = Vec::new();
    if can_book {
        if user.can(LedgerPolicy::configure, ()).await? {
            let lines = BankLine::count_waiting(vereniging).await?;
            if lines > 0 {
                todo.push(json!({ "href": "/te-verwerken", "kind": "bankLines", "count": lines }));
            }
        }
        if user.can(LedgerPolicy::configure, ()).await? {
            let declaraties = Declaratie::count_waiting(vereniging).await?;
            if declaraties > 0 {
                todo.push(json!({ "href": "/declaraties/beoordelen", "kind": "declaraties", "count": declaraties }));
            }
        }
        let documenten = Document::unlinked(vereniging).await?;
        if documenten > 0 {
            todo.push(json!({ "href": "/documenten", "kind": "documenten", "count": documenten }));
        }
        let concepten = Concept::count_of(user).await?;
        if concepten > 0 {
            todo.push(json!({ "href": "/boekingen/concepten", "kind": "concepten", "count": concepten }));
        }
    }

    let saldi: HashMap<_, _> = report::kostenplaats_saldi(boekjaar)
        .await?
        .into_iter()
        .map(|saldo| (saldo.kostenplaats_id, saldo))
        .collect();
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::is_commissie.eq(true))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut commissies = Vec::with_capacity(places.len());
    for place in places {
        let saldo = saldi.get(&place.id);
        if !place.active && saldo.is_none() {
            continue;
        }
        commissies.push(json!({
            "id": place.id,
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
            "href": format!("/rapporten/kostenplaatsen/{}?boekjaar={}", place.id, boekjaar.id),
            "baten": saldo.map_or(Cents::ZERO, |saldo| saldo.baten),
            "lasten": saldo.map_or(Cents::ZERO, |saldo| saldo.lasten),
            "saldo": saldo.map_or(Cents::ZERO, |saldo| saldo.saldo),
        }));
    }

    let found = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::boekjaar_id.eq(boekjaar.id))
        .order_by(JournalEntry::number.desc())
        .limit(LATEST)
        .get()
        .await?;
    let ids: Vec<JournalEntryId> = found.iter().map(|entry| entry.id).collect();
    let latest = report::entry_summaries(vereniging, &ids).await?;
    let mut descriptions = HashMap::with_capacity(found.len());
    for entry in &found {
        descriptions.insert(entry.id, entry.decrypt_description().await?);
    }
    let names = Kostenplaats::labels(vereniging).await?;
    let entries = latest
        .iter()
        .map(|entry| {
            Ok(json!({
                "id": entry.journal_entry_id,
                "number": boekjaar.entry_number(entry.number),
                "date": entry.booked_on,
                "description": descriptions.get(&entry.journal_entry_id).or_abort(500)?,
                "kostenplaats": entry.kostenplaats_id.and_then(|id| names.get(&id)),
                "cents": entry.cents,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    // The lasten booked against the begrote lasten of the current version, Onvoorzien included,
    // and how many kostenplaatsen are near or over their budget.
    let budget = match Begroting::current(boekjaar).await? {
        Some(version) => {
            let total = version
                .lines()
                .await?
                .values()
                .try_fold(version.onvoorzien, |sum, line| sum.checked_add(line.lasten))?;
            // NOTE: no specification governs this: our own design; the share rounds down to a whole
            // percent, so the bar never shows a budget as used before it is.
            let percent = if total > Cents::ZERO {
                result.lasten.max(Cents::ZERO).get().checked_mul(100).or_abort(500)? / total.get()
            } else {
                0
            };
            let warnings = BudgetWarnings::of(boekjaar).await?;
            let count = |wanted: BudgetWarning| {
                warnings
                    .lasten
                    .keys()
                    .filter(|&&id| warnings.of_kostenplaats(id) == Some(wanted))
                    .count()
            };
            Some(json!({
                "booked": result.lasten,
                "total": total,
                "percent": percent,
                "near": count(BudgetWarning::Near),
                "over": count(BudgetWarning::Over),
            }))
        }
        None => None,
    };

    Ok(json!({
        "canBook": can_book,
        "figures": {
            "money": report::money(boekjaar).await?,
            "receivable": report::receivable(boekjaar, today()?).await?,
            "result": result.saldo,
            "lasten": result.lasten,
            "budget": budget,
        },
        "todo": todo,
        "commissies": commissies,
        "entries": entries,
    }))
}

/// Describes the frame of the app for `user`: the vereniging, the user and the pages they may open.
///
/// # Errors
///
/// Returns the database's error, or a key error when the person fields do not decrypt.
pub async fn shell(user: &User) -> laravel::Result<Value> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let person = user.person().await?;
    let reads = user.can(LedgerPolicy::view, ()).await?;
    let books = user.can(LedgerPolicy::book, ()).await?;
    let configures = user.can(LedgerPolicy::configure, ()).await?;
    let kind = user.role().await?.map(|role| role.kind);
    // Te verwerken is the penningmeester's list, which the aspirant-penningmeester reads too.
    let te_verwerken = if reads && matches!(kind, Some(RoleKind::Penningmeester | RoleKind::AspirantPenningmeester)) {
        let mut count = BankLine::count_waiting(user.vereniging_id).await?;
        if configures {
            let due = RecurringBooking::due(user.vereniging_id, today()?).await?.len();
            count = count.checked_add(u64::try_from(due)?).or_abort(500)?;
        }
        Some(count)
    } else {
        None
    };
    let menu = Menu {
        reads,
        te_verwerken,
        concepten: if reads && books {
            Some(Concept::count_of(user).await?)
        } else {
            None
        },
        terugkerend: reads && configures,
        documenten: if reads && books {
            Some(Document::unlinked(user.vereniging_id).await?)
        } else {
            None
        },
        beoordelen: if user.can(DeclaratiePolicy::view_any, ()).await? {
            Some(Declaratie::count_waiting(user.vereniging_id).await?)
        } else {
            None
        },
        btw: reads && BtwStatus::plichtig_since(user.vereniging_id).await?.is_some(),
    };
    let settings = if user.can(RolePolicy::view, ()).await? {
        Some("/settings/vereniging")
    } else if reads {
        Some("/settings/kostenplaatsen")
    } else {
        None
    };
    let navigation = navigation(&menu, |page| match page {
        "instellingen" => settings.map(str::to_owned),
        page => address(page).map(str::to_owned),
    });
    // NOTE: docs/ARCHITECTURE.md 4.11: everything works until the end date, then 30 days read-only.
    let role = kind;
    let last = async |kind| DecisionNotice::last(vereniging.id, kind).await;
    let banner = if vereniging.status == VerenigingStatus::Suspended {
        let reason = last(DecisionKind::Suspended).await?.and_then(|notice| notice.reason);
        Some(json!({ "kind": "suspended", "reason": reason }))
    } else if vereniging.status == VerenigingStatus::Pending {
        // NOTE: docs/ARCHITECTURE.md 4.3: the penningmeester answers the team's question here.
        let can_answer = user.can(LedgerPolicy::configure, ()).await?;
        let question = last(DecisionKind::Question).await?.map(|notice| {
            json!({
                "id": notice.id,
                "text": notice.reason,
                "answered": notice.answer.is_some(),
                "canAnswer": can_answer,
            })
        });
        let extract = user.can(KvkExtractPolicy::upload, ()).await?;
        Some(json!({ "kind": "pending", "question": question, "extract": extract }))
    } else if vereniging.status == VerenigingStatus::Rejected
        && let Some(received) = vereniging.objection_received_on().await?
    {
        // NOTE: verwerkersovereenkomst artikel 15 lid 6: nothing goes while the bezwaar runs, so
        // the banner names no last day.
        let reason = last(DecisionKind::Rejected).await?.and_then(|notice| notice.reason);
        Some(json!({ "kind": "objection", "reason": reason, "date": received }))
    } else if let Some(until) = vereniging.read_only_until(today()?)?
        && vereniging.status == VerenigingStatus::Rejected
    {
        let reason = last(DecisionKind::Rejected).await?.and_then(|notice| notice.reason);
        Some(json!({ "kind": "rejected", "reason": reason, "date": until }))
    } else if let Some(until) = vereniging.read_only_until(today()?)? {
        Some(json!({ "kind": "readonly", "date": until }))
    } else {
        vereniging.leaves_on.map(|on| json!({ "kind": "leaving", "date": on }))
    };
    // The boekjaar is the app's context for whoever reads the books or every declaratie.
    let boekjaar = if role == Some(RoleKind::Kascommissie)
        || user.can(LedgerPolicy::view, ()).await?
        || user.can(DeclaratiePolicy::view_any, ()).await?
    {
        Some(Boekjaren::of(vereniging.id, None).await?.props()?)
    } else {
        None
    };
    let read_only = match role {
        Some(RoleKind::Kascommissie) => Some("kascommissie"),
        Some(RoleKind::AspirantPenningmeester) => Some("aspirant"),
        _ => None,
    };

    Ok(json!({
        "vereniging": vereniging.name,
        "logo": VerenigingLogo::newest(vereniging.id).await?.map(|logo| format!("/settings/logo/{}", logo.id)),
        "user": { "id": user.id, "name": person.name, "email": person.email },
        "account": "/account/profiel",
        "banner": banner,
        "readOnly": read_only,
        "navigation": navigation,
        "boekjaar": boekjaar,
    }))
}

/// What the menu holds for one person: the rights that open a part and the counts of work waiting,
/// each count present only for whoever acts on it.
pub struct Menu {
    /// Reads the books: Boekingen, Documenten, Vaste activa, Relaties, the reports and the year end.
    pub reads: bool,
    pub te_verwerken: Option<u64>,
    pub concepten: Option<u64>,
    pub terugkerend: bool,
    pub documenten: Option<u64>,
    /// Reads every declaratie, with the number waiting for review.
    pub beoordelen: Option<u64>,
    pub btw: bool,
}

/// The address of each page of the menu in the app; the settings page depends on the role.
fn address(page: &str) -> Option<&'static str> {
    Some(match page {
        "overzicht" => "/home",
        "boekingen" => "/boekingen",
        "teVerwerken" => "/te-verwerken",
        "concepten" => "/boekingen/concepten",
        "terugkerend" => "/boekingen/terugkerend",
        "kas" => "/boekingen/kas",
        "documenten" => "/documenten",
        "vasteActiva" => "/vaste-activa",
        "relaties" => "/relaties",
        "declaraties" => "/declaraties",
        "beoordelen" => "/declaraties/beoordelen",
        "alleDeclaraties" => "/declaraties/alle",
        "uitbetalen" => "/declaraties/uitbetalen",
        "betalingenAanPersonen" => "/betalingen-aan-personen",
        "grootboek" => "/rapporten/grootboek",
        "saldibalans" => "/rapporten/saldibalans",
        "balans" => "/rapporten/balans",
        "openstaandePosten" => "/rapporten/openstaande-posten",
        "reserves" => "/rapporten/reserves",
        "resultaat" => "/rapporten/staat-van-baten-en-lasten",
        "kostenplaatsRapport" => "/rapporten/kostenplaatsen",
        "alvOverzicht" => "/rapporten/alv-overzicht",
        "btw" => "/rapporten/btw",
        "herziening" => "/rapporten/herziening",
        "jaarafsluiting" => "/jaarafsluiting",
        _ => return None,
    })
}

/// Builds the menu of `menu`, with each page at the address `href` gives it; a page without an
/// address is left out, so the fixtures show only the pages they render.
pub fn navigation(menu: &Menu, href: impl Fn(&str) -> Option<String>) -> Vec<Value> {
    let item = |page: &str, count: Option<u64>| {
        href(page).map(|href| {
            let mut item = json!({ "href": href, "page": page });
            if let Some(count) = count {
                item["count"] = json!(count);
            }
            item
        })
    };
    let parent = |mut parent: Value, children: Vec<Option<Value>>| {
        let children: Vec<Value> = children.into_iter().flatten().collect();
        if !children.is_empty() {
            parent["children"] = json!(children);
        }
        parent
    };
    let mut items: Vec<Option<Value>> = vec![item("overzicht", None)];
    if menu.reads {
        items.push(item("boekingen", None).map(|boekingen| {
            parent(
                boekingen,
                vec![
                    menu.te_verwerken.and_then(|count| item("teVerwerken", Some(count))),
                    // Concepten are the own drafts of whoever books.
                    menu.concepten.and_then(|count| item("concepten", Some(count))),
                    menu.terugkerend.then(|| item("terugkerend", None)).flatten(),
                    item("kas", None),
                ],
            )
        }));
        items.push(item("documenten", menu.documenten));
        items.push(item("vasteActiva", None));
        items.push(item("relaties", None));
    }
    // Every member hands in declaraties; whoever reads them all sees the queue as well.
    let mut declaraties = Vec::new();
    if let Some(count) = menu.beoordelen {
        declaraties.push(item("beoordelen", Some(count)));
        declaraties.push(item("alleDeclaraties", None));
    }
    // NOTE: docs/ARCHITECTURE.md 6.1: the bestuur, the kascommissie and the aspirant-penningmeester
    // see the register of payments to people; decision on #131 (2026-12-18): every role reads the
    // payment files and the penningmeester pays.
    if menu.reads {
        declaraties.push(item("uitbetalen", None));
        declaraties.push(item("betalingenAanPersonen", None));
    }
    items.push(item("declaraties", None).map(|item| parent(item, declaraties)));
    if menu.reads {
        let mut rapporten = vec![
            item("grootboek", None),
            item("saldibalans", None),
            item("balans", None),
            item("openstaandePosten", None),
            item("reserves", None),
            item("resultaat", None),
            item("kostenplaatsRapport", None),
            item("alvOverzicht", None),
        ];
        if menu.btw {
            rapporten.push(item("btw", None));
            rapporten.push(item("herziening", None));
        }
        items.push(Some(parent(json!({ "page": "rapporten" }), rapporten)));
        items.push(item("jaarafsluiting", None));
    }
    let mut navigation = vec![json!({ "items": items.into_iter().flatten().collect::<Vec<_>>() })];
    if let Some(settings) = item("instellingen", None) {
        navigation.push(json!({ "end": true, "items": [settings] }));
    }
    navigation
}
