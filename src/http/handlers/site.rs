// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The public site of opencash.nl: its pages, the legal texts, and the files search engines and
//! security researchers read.

use std::collections::HashMap;
use std::fmt::Write;

use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use serde::{Deserialize, Serialize};

use crate::config::site::Publisher;
use crate::models::{Locale, Signup};

/// A page of the public site besides the home page and the legal texts.
#[derive(Clone, Copy)]
enum SitePage {
    Features,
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
    const ALL: [Self; 4] = [Self::Features, Self::Security, Self::About, Self::Contact];

    /// Returns the path, which is also the page's key in `lang/<locale>/site.json`.
    fn slug(self) -> &'static str {
        match self {
            Self::Features => "functies",
            Self::Security => "veiligheid",
            Self::About => "over",
            Self::Contact => "contact",
        }
    }

    fn component(self) -> &'static str {
        match self {
            Self::Features => "Site/Features",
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

/// Sets the server-rendered title, description and canonical link of the page named `key`.
fn describe(request: &Request, key: &str) -> laravel::Result<()> {
    let pages: HashMap<&str, Strings> = serde_json::from_str(match Locale::of(request) {
        Locale::Nl => include_str!("../../../lang/nl/site.json"),
        Locale::En => include_str!("../../../lang/en/site.json"),
    })?;
    let strings = pages.get(key).ok_or_else(|| laravel::abort(500))?;
    let title = Head::new();
    let title = if key == "home" {
        title.exact_title(strings.title)
    } else {
        title.title(strings.title)
    };
    head::merge(title.description(strings.description).canonical());
    Ok(())
}

/// Shows the home page to a guest; the route sends a signed-in user to the app's home page.
pub async fn home(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    describe(&request, "home")?;
    Ok(inertia::render(
        "Site/Home",
        props! { publisher => publisher.identity(), signupsOpen => Signup::are_open().await? },
    ))
}

/// Shows what OpenCash does and what is planned.
pub async fn features(publisher: Section<Publisher>, request: Request) -> laravel::Result<Page> {
    SitePage::Features.render(&publisher, &request).await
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

/// Lists every public page for search engines (sitemaps.org protocol 0.9).
pub async fn sitemap() -> Response {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    let paths = std::iter::once(String::from("/"))
        .chain(SitePage::ALL.map(|page| format!("/{}", page.slug())))
        .chain(LegalDocument::ALL.map(|document| format!("/juridisch/{}", document.slug())));
    for path in paths {
        let _ = writeln!(xml, "  <url><loc>{}</loc></url>", url::to(&path));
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
