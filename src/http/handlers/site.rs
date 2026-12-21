// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The public site of opencash.nl: its pages, the legal texts, and the files search engines and
//! security researchers read.

use std::collections::HashMap;
use std::fmt::Write;

use laravel::config::Section;
use laravel::head::schema::{Organization, Thing};
use laravel::head::{self, Head, OgImage, OgType, Robots, TwitterCard};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::site::Publisher;
use crate::models::{Locale, Signup};

/// A page of the public site besides the home page and the legal texts.
#[derive(Clone, Copy)]
enum SitePage {
    Features,
    Pricing,
    Security,
    About,
    Contact,
}

/// A legal text of the repository that the site shows, by the path it has under `/juridisch`.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LegalDocument {
    Privacyverklaring,
    Verwerkersovereenkomst,
    Gebruiksvoorwaarden,
    Toegankelijkheid,
    KwetsbaarheidMelden,
    Export,
    ModelDpia,
    ModelPrivacyverklaring,
    ModelRegister,
}

impl SitePage {
    const ALL: [Self; 5] = [
        Self::Features,
        Self::Pricing,
        Self::Security,
        Self::About,
        Self::Contact,
    ];

    /// Returns the path, which is also the page's key in `lang/<locale>/site.json`.
    fn slug(self) -> &'static str {
        match self {
            Self::Features => "functies",
            Self::Pricing => "prijzen",
            Self::Security => "veiligheid",
            Self::About => "over",
            Self::Contact => "contact",
        }
    }

    fn component(self) -> &'static str {
        match self {
            Self::Features => "Site/Features",
            Self::Pricing => "Site/Pricing",
            Self::Security => "Site/Security",
            Self::About => "Site/About",
            Self::Contact => "Site/Contact",
        }
    }

    async fn render(self, publisher: &Publisher, request: &Request) -> laravel::Result<Page> {
        describe(request, self.slug())?;
        Ok(inertia::render(
            self.component(),
            props! { publisher => publisher.identity(), signupsOpen => Signup::are_open().await? },
        ))
    }
}

/// A Markdown text with the language it is written in and the repository folder its relative
/// links start from.
#[derive(Serialize)]
struct Text {
    markdown: &'static str,
    lang: Locale,
    folder: &'static str,
}

impl LegalDocument {
    const ALL: [Self; 9] = [
        Self::Privacyverklaring,
        Self::Verwerkersovereenkomst,
        Self::Gebruiksvoorwaarden,
        Self::Export,
        Self::ModelDpia,
        Self::ModelPrivacyverklaring,
        Self::ModelRegister,
        Self::Toegankelijkheid,
        Self::KwetsbaarheidMelden,
    ];

    fn slug(self) -> &'static str {
        match self {
            Self::Privacyverklaring => "privacyverklaring",
            Self::Verwerkersovereenkomst => "verwerkersovereenkomst",
            Self::Gebruiksvoorwaarden => "gebruiksvoorwaarden",
            Self::Toegankelijkheid => "toegankelijkheid",
            Self::KwetsbaarheidMelden => "kwetsbaarheid-melden",
            Self::Export => "export",
            Self::ModelDpia => "model-dpia",
            Self::ModelPrivacyverklaring => "model-privacyverklaring",
            Self::ModelRegister => "model-register",
        }
    }

    /// Returns the text in the reader's language where the repository has one; the
    /// verwerkersovereenkomst, the gebruiksvoorwaarden and the models for a vereniging's own privacy
    /// records are Dutch only, the accessibility and security policies English only.
    fn text(self, locale: Locale) -> Text {
        let (markdown, lang, folder) = match (self, locale) {
            (Self::Privacyverklaring, Locale::Nl) => (
                include_str!("../../../docs/legal/privacyverklaring.md"),
                Locale::Nl,
                "docs/legal/",
            ),
            (Self::Privacyverklaring, Locale::En) => (
                include_str!("../../../docs/legal/privacy-statement.md"),
                Locale::En,
                "docs/legal/",
            ),
            (Self::Verwerkersovereenkomst, _) => (
                include_str!("../../../docs/legal/verwerkersovereenkomst.md"),
                Locale::Nl,
                "docs/legal/",
            ),
            (Self::Gebruiksvoorwaarden, _) => (
                include_str!("../../../docs/legal/gebruiksvoorwaarden.md"),
                Locale::Nl,
                "docs/legal/",
            ),
            (Self::Export, Locale::Nl) => (
                include_str!("../../../docs/legal/exportformaten.md"),
                Locale::Nl,
                "docs/legal/",
            ),
            (Self::Export, Locale::En) => (
                include_str!("../../../docs/legal/export-formats.md"),
                Locale::En,
                "docs/legal/",
            ),
            (Self::ModelDpia, _) => (
                include_str!("../../../docs/legal/model-dpia.md"),
                Locale::Nl,
                "docs/legal/",
            ),
            (Self::ModelPrivacyverklaring, _) => (
                include_str!("../../../docs/legal/model-privacyverklaring.md"),
                Locale::Nl,
                "docs/legal/",
            ),
            (Self::ModelRegister, _) => (
                include_str!("../../../docs/legal/model-register.md"),
                Locale::Nl,
                "docs/legal/",
            ),
            (Self::Toegankelijkheid, _) => (include_str!("../../../ACCESSIBILITY.md"), Locale::En, ""),
            (Self::KwetsbaarheidMelden, _) => (include_str!("../../../SECURITY.md"), Locale::En, ""),
        };
        Text { markdown, lang, folder }
    }
}

/// The title and description of one page, from `lang/<locale>/site.json`.
#[derive(Deserialize)]
struct Strings<'a> {
    title: &'a str,
    description: &'a str,
}

/// Reads the titles and descriptions of the public pages in a language.
fn pages(locale: Locale) -> serde_json::Result<HashMap<&'static str, Strings<'static>>> {
    serde_json::from_str(match locale {
        Locale::Nl => include_str!("../../../lang/nl/site.json"),
        Locale::En => include_str!("../../../lang/en/site.json"),
    })
}

/// Returns the address of a public page in a language: Dutch without a query, English with
/// `?lang=en`, which [`HandleInertiaRequests`](crate::http::middleware::HandleInertiaRequests)
/// reads.
fn address(path: &str, locale: Locale) -> String {
    match locale {
        Locale::Nl => url::to(path),
        Locale::En => format!("{}?lang=en", url::to(path)),
    }
}

/// Sets the server-rendered head of the page named `key`: its title, description, canonical link
/// and language alternates, the link preview and the robots' consent the app's pages lack.
// NOTE: Google Search Central, "Localized versions of your pages": every version names itself and
// each other version, with x-default for the page a visitor without a language gets.
fn describe(request: &Request, key: &str) -> laravel::Result<()> {
    let locale = Locale::of(request);
    let pages = pages(locale)?;
    let strings = pages.get(key).ok_or_else(|| laravel::abort(500))?;
    let home = pages.get("home").ok_or_else(|| laravel::abort(500))?;
    let head = if key == "home" {
        Head::new().exact_title(strings.title)
    } else {
        Head::new().title(strings.title)
    };
    let path = request.path();
    let (tag, og_locale) = match locale {
        Locale::Nl => ("nl", "nl_NL"),
        Locale::En => ("en", "en_GB"),
    };
    head::merge(
        head.description(strings.description)
            .canonical_url(address(path, locale))
            .alternate("nl", address(path, Locale::Nl))
            .alternate("en", address(path, Locale::En))
            .alternate("x-default", address(path, Locale::Nl))
            .robots([Robots::All])
            .og_type(OgType::Website)
            .og_site_name(&laravel::config().app.name)
            .og_locale(og_locale)
            .og_image(
                OgImage::new(format!("/og/opencash-{tag}.png"))
                    .alt(home.title)
                    .size(1200, 630),
            )
            .twitter_card(TwitterCard::SummaryLargeImage),
    );
    Ok(())
}

/// Describes the stichting and OpenCash for search engines, as the footer and the pricing page
/// do: the stichting with the details its configuration sets, OpenCash free of charge.
fn structured_data(publisher: &Publisher, request: &Request) -> laravel::Result<()> {
    let pages = pages(Locale::of(request))?;
    let home = pages.get("home").ok_or_else(|| laravel::abort(500))?;
    let identity = publisher.identity();
    let mut head = Head::new();
    if let Some(name) = identity.name {
        let mut organization = Organization::new()
            .name(name)
            .url(url::to("/"))
            .logo(url::to("/icon-512.png"));
        if let Some(email) = identity.email {
            organization = organization.set("email", email);
        }
        if let Some(address) = identity.address {
            organization = organization.set("address", address);
        }
        if let Some(kvk) = identity.kvk {
            organization = organization.set(
                "identifier",
                json!({ "@type": "PropertyValue", "propertyID": "KvK", "value": kvk }),
            );
        }
        head = head.schema(organization);
    }
    let mut application = Thing::new("SoftwareApplication")
        .set("name", &laravel::config().app.name)
        .set("description", home.description)
        .set("url", url::to("/"))
        .set("applicationCategory", "BusinessApplication")
        .set("operatingSystem", "Web")
        .set("inLanguage", ["nl", "en"])
        .set("isAccessibleForFree", true)
        .set(
            "offers",
            json!({ "@type": "Offer", "price": "0", "priceCurrency": "EUR" }),
        );
    if let Some(name) = identity.name {
        application = application.set("publisher", json!({ "@type": "Organization", "name": name }));
    }
    head::merge(head.schema(application));
    Ok(())
}

/// Shows the home page to a guest; the route sends a signed-in user to the app's home page.
pub async fn home(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    describe(&request, "home")?;
    structured_data(&publisher, &request)?;
    Ok(inertia::render(
        "Site/Home",
        props! { publisher => publisher.identity(), signupsOpen => Signup::are_open().await? },
    ))
}

/// Shows what OpenCash does, each part with a screenshot.
pub async fn features(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    SitePage::Features.render(&publisher, &request).await
}

/// The prices the pricing page names, in euro cents, as read on `checked` from each provider's own
/// pricing page; the page cites the sources. The list prices exclude btw; what OpenCash itself
/// costs is shown including it, because the stichting cannot reclaim btw.
#[derive(Serialize)]
struct Prices {
    checked: &'static str,
    hetzner_app: i64,
    hetzner_vault: i64,
    hetzner_storage: i64,
    domain_now: i64,
    domain_year: i64,
    app: i64,
    vault: i64,
    storage: i64,
    domain_year_incl: i64,
    domain_month: i64,
    total: i64,
    mollie_ideal: i64,
    congressus_start: i64,
    congressus_plus: i64,
    congressus_member: i64,
}

/// Adds 21% btw to an amount without it, rounded half up to whole cents.
const fn with_btw(cents: i64) -> i64 {
    (cents * 121 + 50) / 100
}

// NOTE: Hetzner's cost-optimized and Object Storage pages and Congressus's tarieven page list these
// prices excl. 21% btw; the .nl renewal at Vimexx from 2027-01-01 is the stichting's own statement.
// Btw is rounded half up per line (the domain per year, then its monthly share half up) and the total
// is the sum of the lines, so the table adds up. Google Workspace and Sentry are sponsored.
const HETZNER_APP: i64 = 1099;
const HETZNER_VAULT: i64 = 649;
const HETZNER_STORAGE: i64 = 649;
const DOMAIN_YEAR: i64 = 699;
const DOMAIN_MONTH: i64 = (with_btw(DOMAIN_YEAR) + 6) / 12;
const PRICES: Prices = Prices {
    checked: "2026-12-20",
    hetzner_app: HETZNER_APP,
    hetzner_vault: HETZNER_VAULT,
    hetzner_storage: HETZNER_STORAGE,
    domain_now: 657,
    domain_year: DOMAIN_YEAR,
    app: with_btw(HETZNER_APP),
    vault: with_btw(HETZNER_VAULT),
    storage: with_btw(HETZNER_STORAGE),
    domain_year_incl: with_btw(DOMAIN_YEAR),
    domain_month: DOMAIN_MONTH,
    total: with_btw(HETZNER_APP) + with_btw(HETZNER_VAULT) + with_btw(HETZNER_STORAGE) + DOMAIN_MONTH,
    mollie_ideal: 32,
    congressus_start: 2900,
    congressus_plus: 4400,
    congressus_member: 10,
};

/// Shows that OpenCash costs nothing, what it costs to run, and what the integrations cost
/// elsewhere.
pub async fn pricing(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    describe(&request, SitePage::Pricing.slug())?;
    Ok(inertia::render(
        SitePage::Pricing.component(),
        props! {
            publisher => publisher.identity(),
            signupsOpen => Signup::are_open().await?,
            prices => PRICES,
        },
    ))
}

/// Shows how OpenCash protects a vereniging's bookkeeping.
pub async fn security(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    SitePage::Security.render(&publisher, &request).await
}

/// Shows who makes OpenCash and how it is paid for and governed.
pub async fn about(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    SitePage::About.render(&publisher, &request).await
}

/// Shows the ways to reach OpenCash.
pub async fn contact(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    SitePage::Contact.render(&publisher, &request).await
}

/// Shows a legal text from the repository's own file, so the site never holds a copy.
pub async fn legal(
    publisher: Section<Publisher>,
    Params(document): Params<LegalDocument>,
    request: Request,
) -> laravel::Result<Page> {
    describe(&request, document.slug())?;
    Ok(inertia::render(
        "Site/Legal",
        props! {
            publisher => publisher.identity(),
            signupsOpen => Signup::are_open().await?,
            text => document.text(Locale::of(&request)),
        },
    ))
}

/// Lists every public page in both languages for search engines, each with its alternates.
// NOTE: sitemaps.org protocol 0.9, and Google Search Central, "Localized versions of your pages":
// a sitemap's xhtml:link elements name every language version of a URL, itself included.
pub async fn sitemap() -> Response {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n",
    );
    let paths = std::iter::once(String::from("/"))
        .chain(SitePage::ALL.map(|page| format!("/{}", page.slug())))
        .chain(LegalDocument::ALL.map(|document| format!("/juridisch/{}", document.slug())));
    for path in paths {
        let (dutch, english) = (address(&path, Locale::Nl), address(&path, Locale::En));
        for loc in [&dutch, &english] {
            let _ = writeln!(
                xml,
                "  <url><loc>{loc}</loc>\
                 <xhtml:link rel=\"alternate\" hreflang=\"nl\" href=\"{dutch}\"/>\
                 <xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"{english}\"/>\
                 <xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"{dutch}\"/></url>",
            );
        }
    }
    xml.push_str("</urlset>\n");
    xml.with_header("content-type", "application/xml; charset=utf-8")
}

/// Lets every crawler in and names the sitemap.
pub async fn robots() -> Response {
    format!("User-agent: *\nAllow: /\n\nSitemap: {}\n", url::to("/sitemap.xml"))
        .with_header("content-type", "text/plain; charset=utf-8")
}

/// Tells a security researcher where to report a vulnerability.
// NOTE: RFC 9116 2.5 and 3: text/plain under /.well-known/, the Contacts in order of preference
// (2.5.3), Expires less than a year ahead (2.5.5), counted from the request that builds the file.
pub async fn security_txt() -> Response {
    let expires = laravel::now().plus(364.days()).timestamp();
    format!(
        "Contact: mailto:security@opencash.nl\n\
         Contact: https://github.com/OpenHospi/OpenCash/security/advisories/new\n\
         Expires: {}\n\
         Preferred-Languages: nl, en\n\
         Canonical: {}\n\
         Policy: https://github.com/OpenHospi/OpenCash/blob/main/SECURITY.md\n",
        expires.strftime("%Y-%m-%dT%H:%M:%SZ"),
        url::to("/.well-known/security.txt"),
    )
    .with_header("content-type", "text/plain; charset=utf-8")
}
