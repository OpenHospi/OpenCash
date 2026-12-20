// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Received e-invoices (UBL) kept as documents, with the purchase booking OpenCash proposes.

use app::models::report::btw_figures;
use app::models::{
    BtwPlicht, BtwStatus, Document, Grant, JournalEntry, JournalLine, Relatie, Role, User, VerenigingId,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use super::bank_import::number;
use super::documents::{pdf, session, stored};
use super::verenigingen::{give_role, member, vereniging};

/// A synthetic SI-UBL 2.0 invoice: 100.00 at 21 % and 50.00 at 9 %, 175.50 due to
/// NL05TEST0417164300, optionally with an embedded PDF.
pub(crate) fn invoice(number: &str, embedded: Option<&[u8]>) -> String {
    let attachment = embedded.map_or_else(String::new, |bytes| {
        format!(
            r#"<cac:AdditionalDocumentReference><cbc:ID>{number}</cbc:ID><cac:Attachment>
            <cbc:EmbeddedDocumentBinaryObject mimeCode="application/pdf" filename="{number}.pdf">{}</cbc:EmbeddedDocumentBinaryObject>
            </cac:Attachment></cac:AdditionalDocumentReference>"#,
            STANDARD.encode(bytes)
        )
    });
    let category = |percent: &str| {
        format!(
            "<cac:TaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>{percent}</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>"
        )
    };
    let line = |id: &str, amount: &str, percent: &str| {
        format!(
            r#"<cac:InvoiceLine><cbc:ID>{id}</cbc:ID><cbc:InvoicedQuantity unitCode="C62">1</cbc:InvoicedQuantity>
            <cbc:LineExtensionAmount currencyID="EUR">{amount}</cbc:LineExtensionAmount>
            <cac:Item><cbc:Name>Drukwerk</cbc:Name><cac:ClassifiedTaxCategory><cbc:ID>S</cbc:ID><cbc:Percent>{percent}</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:ClassifiedTaxCategory></cac:Item>
            <cac:Price><cbc:PriceAmount currencyID="EUR">{amount}</cbc:PriceAmount></cac:Price></cac:InvoiceLine>"#
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"
    xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"
    xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">
  <cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:fdc:nen.nl:nlcius:v1.0</cbc:CustomizationID>
  <cbc:ID>{number}</cbc:ID>
  <cbc:IssueDate>2026-11-03</cbc:IssueDate>
  <cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>
  <cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>
  {attachment}
  <cac:AccountingSupplierParty><cac:Party>
    <cac:PartyName><cbc:Name>Drukkerij Voorbeeld</cbc:Name></cac:PartyName>
    <cac:PartyTaxScheme><cbc:CompanyID>NL000000000B01</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>
    <cac:PartyLegalEntity><cbc:RegistrationName>Drukkerij Voorbeeld B.V.</cbc:RegistrationName></cac:PartyLegalEntity>
  </cac:Party></cac:AccountingSupplierParty>
  <cac:AccountingCustomerParty><cac:Party>
    <cac:PartyLegalEntity><cbc:RegistrationName>Studievereniging Voorbeeld</cbc:RegistrationName></cac:PartyLegalEntity>
  </cac:Party></cac:AccountingCustomerParty>
  <cac:PaymentMeans><cbc:PaymentMeansCode>30</cbc:PaymentMeansCode>
    <cac:PayeeFinancialAccount><cbc:ID>NL05TEST0417164300</cbc:ID></cac:PayeeFinancialAccount></cac:PaymentMeans>
  <cac:TaxTotal>
    <cbc:TaxAmount currencyID="EUR">25.50</cbc:TaxAmount>
    <cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">21.00</cbc:TaxAmount>{high}</cac:TaxSubtotal>
    <cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">50.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">4.50</cbc:TaxAmount>{low}</cac:TaxSubtotal>
  </cac:TaxTotal>
  <cac:LegalMonetaryTotal>
    <cbc:LineExtensionAmount currencyID="EUR">150.00</cbc:LineExtensionAmount>
    <cbc:TaxExclusiveAmount currencyID="EUR">150.00</cbc:TaxExclusiveAmount>
    <cbc:TaxInclusiveAmount currencyID="EUR">175.50</cbc:TaxInclusiveAmount>
    <cbc:PayableAmount currencyID="EUR">175.50</cbc:PayableAmount>
  </cac:LegalMonetaryTotal>
  {first}{second}
</Invoice>
"#,
        high = category("21"),
        low = category("9"),
        first = line("1", "100.00", "21"),
        second = line("2", "50.00", "9"),
    )
}

async fn upload(app: &Application, a: VerenigingId, actor: &User, bytes: impl Into<Vec<u8>>) -> TestResponse {
    app.post("/documenten")
        .acting_as(actor)
        .with_session(session(a))
        .attach("files[]", Attachment::from_data(bytes.into(), "factuur.xml"))
        .await
}

async fn btw_plichtig(a: VerenigingId, pen: &User) -> laravel::Result<()> {
    a.scope(async || BtwStatus::set(pen, date(2026, 9, 1), BtwPlicht::BtwPlichtig).await)
        .await?;
    Ok(())
}

// NOTE: BW 2:10 lid 4 and AWR art. 52 lid 5: the e-invoice is the source document and is kept byte
// for byte; its amount due, date and seller fill the inbox as an uploader would type them.
#[laravel::test]
async fn an_e_invoice_is_kept_as_it_came_and_books_nothing(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let xml = invoice("F-2026-0042", None);

    upload(&app, a, &pen, xml.clone()).await.assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    assert_eq!(document.pages, 0, "an e-invoice without a PDF has no page to show");
    assert_eq!(document.cents.map(|cents| cents.get()), Some(17_550));
    assert_eq!(document.dated_on, Some(date(2026, 11, 3)));
    assert_eq!(document.journal_entry_id, None);
    app.get("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("inbox.0.cents", 17_550)
        .equals("inbox.0.datedOn", "2026-11-03")
        .equals("inbox.0.counterparty", "Drukkerij Voorbeeld B.V.")
        .equals("inbox.0.pages", Value::Array(Vec::new()));
    let file = app
        .get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    file.assert_ok()
        .assert_header("content-type", "application/xml")
        .assert_header_contains("content-disposition", ".xml");
    assert_eq!(
        file.bytes().as_ref(),
        xml.as_bytes(),
        "the XML comes back byte for byte"
    );
    for stored in stored(&disk).await? {
        assert!(
            !stored.windows(19).any(|part| part == b"Drukkerij Voorbeeld"),
            "only ciphertext is stored"
        );
    }
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0, "nothing is booked on upload");
        assert_eq!(Relatie::query().count().await?, 0, "the seller waits for the booking");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_pdf_an_e_invoice_embeds_is_its_preview(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;

    upload(&app, a, &pen, invoice("F-1", Some(&pdf())))
        .await
        .assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    assert_eq!(document.pages, 1);
    app.get(format!("/documenten/{}/pagina/1", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg");
    Ok(())
}

// NOTE: Wet OB 1968 art. 15 lid 1 onder a: the voorbelasting is the VAT the invoice states per rate.
#[laravel::test]
async fn an_e_invoice_proposes_its_purchase_booking_per_rate(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    btw_plichtig(a, &pen).await?;
    upload(&app, a, &pen, invoice("F-2026-0042", None))
        .await
        .assert_redirect();
    let document = a
        .scope(async || Ok(Document::query().first_or_fail().await?.id))
        .await?;
    let voorbelasting = number(a, "1610").await?;
    let crediteuren = number(a, "1400").await?;
    let line =
        |account: Option<_>, debit: Option<i64>, credit: Option<i64>, rubriek: Option<&str>, relatie: Option<i64>| {
            json!({
                "account": account, "kostenplaats": null, "subkostenplaats": null, "cents": null,
                "debit": debit, "credit": credit, "btw": null, "btw_cents": null, "rubriek": rubriek,
                "rgs_mutatie": null, "relatie": relatie,
            })
        };

    app.get(format!("/boekingen/nieuw?document={document}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .equals("document.purchase.reverseCharge", Value::Null)
        .equals("document.purchase.form.kind", "memoriaal")
        .equals("document.purchase.form.date", "2026-11-03")
        .equals(
            "document.purchase.form.description",
            "Drukkerij Voorbeeld B.V. F-2026-0042",
        )
        .equals(
            "document.purchase.form.lines",
            json!([
                line(None, Some(10_000), None, Some("5b"), None),
                line(Some(voorbelasting), Some(2_100), None, Some("5b"), None),
                line(None, Some(5_000), None, Some("5b"), None),
                line(Some(voorbelasting), Some(450), None, Some("5b"), None),
                line(Some(crediteuren), None, Some(17_550), None, None),
            ]),
        );
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0, "a proposal books nothing");
        Ok(())
    })
    .await
}

// NOTE: Wet OB 1968 art. 15 lid 1: without btw-plicht nothing is deducted, so the VAT is a cost.
#[laravel::test]
async fn without_btw_plicht_the_vat_of_an_e_invoice_is_part_of_the_cost(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    upload(&app, a, &pen, invoice("F-1", None)).await.assert_redirect();
    let document = a
        .scope(async || Ok(Document::query().first_or_fail().await?.id))
        .await?;

    app.get(format!("/boekingen/nieuw?document={document}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("document.purchase.form.lines", 3)
        .equals("document.purchase.form.lines.0.debit", 12_100)
        .equals("document.purchase.form.lines.0.rubriek", Value::Null)
        .equals("document.purchase.form.lines.1.debit", 5_450)
        .equals("document.purchase.form.lines.2.credit", 17_550);
    Ok(())
}

// NOTE: EN 16931 BT-1 identifies an invoice within its seller; the same invoice is kept once
// (ASVS 5.0 2.2.3, the blind index unique per vereniging).
#[laravel::test]
async fn the_same_e_invoice_is_kept_once_per_vereniging(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;

    upload(&app, a, &pen_a, invoice("F-1", None)).await.assert_redirect();
    upload(&app, a, &pen_a, invoice("F-1", Some(&pdf())))
        .await
        .assert_invalid_messages(&[("files", "invoiceDuplicate")]);
    upload(&app, a, &pen_a, invoice("F-2", None)).await.assert_redirect();
    upload(&app, b, &pen_b, invoice("F-1", None)).await.assert_redirect();
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 2);
        assert_eq!(Relatie::query().count().await?, 0, "an upload adds no relatie");
        Ok(())
    })
    .await?;
    b.scope(async || {
        assert_eq!(Document::query().count().await?, 1);
        Ok(())
    })
    .await
}

// NOTE: EN 16931 BR-CO-15 and BR-S-08 (CEN/TC 434 schematron, vendored with SI-UBL 2.0): totals
// that do not add up are refused, naming the business term.
#[laravel::test]
async fn an_e_invoice_whose_amounts_do_not_add_up_is_refused_naming_the_term(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let unbalanced = invoice("F-1", None).replace(
        r#"<cbc:TaxInclusiveAmount currencyID="EUR">175.50</cbc:TaxInclusiveAmount>"#,
        r#"<cbc:TaxInclusiveAmount currencyID="EUR">175.51</cbc:TaxInclusiveAmount>"#,
    );
    let rate = invoice("F-2", None).replace(
        r#"<cbc:TaxableAmount currencyID="EUR">50.00</cbc:TaxableAmount>"#,
        r#"<cbc:TaxableAmount currencyID="EUR">49.00</cbc:TaxableAmount>"#,
    );
    let float = invoice("F-3", None).replace(
        r#"<cbc:PayableAmount currencyID="EUR">175.50</cbc:PayableAmount>"#,
        r#"<cbc:PayableAmount currencyID="EUR">1.755e2</cbc:PayableAmount>"#,
    );
    let dollars = invoice("F-4", None).replace(
        "<cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>",
        "<cbc:DocumentCurrencyCode>USD</cbc:DocumentCurrencyCode>",
    );

    for (xml, message) in [
        (unbalanced, "invoiceUnbalanced|TaxInclusiveAmount (BT-112)"),
        (rate, "invoiceUnbalanced|TaxableAmount (BT-116)"),
        (float, "invoiceUnreadable|PayableAmount (BT-115)"),
        (dollars, "invoiceCurrency"),
    ] {
        upload(&app, a, &pen, xml)
            .await
            .assert_invalid_messages(&[("files", message)]);
    }
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        assert_eq!(Relatie::query().count().await?, 0);
        Ok(())
    })
    .await
}

// NOTE: OWASP XML Security Cheat Sheet, "XML Entity Expansion" and "XML External Entity": a
// document type declaration is refused before any entity is read, and so is any other XML.
#[laravel::test]
async fn hostile_or_foreign_xml_is_refused(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let lol = invoice("F-1", None).replacen(
        "<Invoice ",
        r#"<!DOCTYPE Invoice [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]>
<Invoice "#,
        1,
    );
    let external = invoice("F-2", None).replacen(
        "<Invoice ",
        r#"<!DOCTYPE Invoice [<!ENTITY x SYSTEM "file:///etc/passwd">]>
<Invoice "#,
        1,
    );
    let undeclared = invoice("F-3", None).replace("<cbc:ID>F-3</cbc:ID>", "<cbc:ID>&x;</cbc:ID>");
    let html = "<?xml version=\"1.0\"?><html><body>factuur</body></html>".to_owned();
    let empty =
        "<?xml version=\"1.0\"?><Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"/>".to_owned();

    for (xml, message) in [
        (lol, "invoiceKind"),
        (external, "invoiceKind"),
        (undeclared, "invoiceKind"),
        (html, "invoiceKind"),
        (empty, "invoiceMissing|CustomizationID (BT-24)"),
    ] {
        upload(&app, a, &pen, xml)
            .await
            .assert_invalid_messages(&[("files", message)]);
    }
    let markup = format!(
        "<?xml version=\"1.0\"?><Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\">{}</Invoice>",
        "<a/>".repeat(200_000)
    );
    upload(&app, a, &pen, markup)
        .await
        .assert_invalid_messages(&[("files", "invoiceKind")]);
    assert!(stored(&disk).await?.is_empty());
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn only_bookers_upload_an_e_invoice(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (readers, outsider) = a
        .scope(async || {
            let mut readers = Vec::new();
            for (name, grant) in [
                ("bestuurslid", Grant::Bestuur),
                (
                    "kas",
                    Grant::Kascommissie {
                        appointed_on: date(2026, 10, 1),
                    },
                ),
                ("aspirant", Grant::AspirantPenningmeester),
            ] {
                let holder = member(name).await?;
                give_role(&pen, holder.id, grant).await?;
                readers.push(holder);
            }
            Ok((readers, member("lid").await?))
        })
        .await?;

    for actor in readers.iter().chain([&outsider]) {
        upload(&app, a, actor, invoice("F-1", None)).await.assert_forbidden();
    }
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 0);
        assert_eq!(Relatie::query().count().await?, 0);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn another_vereniging_gets_no_proposal_of_an_e_invoice(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    upload(&app, a, &pen_a, invoice("F-1", None)).await.assert_redirect();
    let document = a
        .scope(async || Ok(Document::query().first_or_fail().await?.id))
        .await?;

    for path in [
        format!("/boekingen/nieuw?document={document}"),
        format!("/documenten/{document}/bestand"),
    ] {
        app.get(&path)
            .acting_as(&pen_b)
            .with_session(session(b))
            .await
            .assert_not_found();
    }
    Ok(())
}

/// The invoice of [`invoice`] as a credit note (UBL CreditNote-2, type code 381).
fn credit_note(number: &str) -> String {
    invoice(number, None)
        .replace("<Invoice ", "<CreditNote ")
        .replace("</Invoice>", "</CreditNote>")
        .replace("xsd:Invoice-2", "xsd:CreditNote-2")
        .replace(
            "<cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>",
            "<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>",
        )
        .replace("InvoiceLine>", "CreditNoteLine>")
        .replace("InvoicedQuantity", "CreditedQuantity")
}

#[laravel::test]
async fn a_credit_note_proposes_the_purchase_booking_on_the_other_sides(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    btw_plichtig(a, &pen).await?;
    upload(&app, a, &pen, invoice("F-1", None)).await.assert_redirect();
    upload(&app, a, &pen, credit_note("F-1")).await.assert_redirect();
    let document = a
        .scope(async || Ok(Document::query().order_by(Document::id).get().await?[1].id))
        .await?;

    app.get(format!("/boekingen/nieuw?document={document}"))
        .acting_as(&pen)
        .with_session(session(a))
        .await
        .assert_inertia()
        .has_count("document.purchase.form.lines", 5)
        .equals("document.purchase.form.lines.0.credit", 10_000)
        .equals("document.purchase.form.lines.1.credit", 2_100)
        .equals("document.purchase.form.lines.4.debit", 17_550);
    Ok(())
}

// NOTE: PASR NL §6 (OpenPeppol, "Peppol Authority Specific Requirements" of the Netherlands; pinned
// as `openpeppol/nl-pasr.pdf` by scripts/vendor/cached-pages.sh, cache only): a receiver in the
// Netherlands is registered for NLCIUS, currently SI-UBL 2.0, next to Peppol BIS Billing 3.0, so the
// upload takes both and refuses either unbalanced.
#[laravel::test]
async fn si_ubl_and_peppol_bis_invoices_are_kept_and_refused_alike(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let si_ubl = "urn:cen.eu:en16931:2017#compliant#urn:fdc:nen.nl:nlcius:v1.0";
    let peppol_bis = "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0";

    for (number, customization) in [("S-1", si_ubl), ("P-1", peppol_bis)] {
        let xml = invoice(number, None).replacen(si_ubl, customization, 1);
        let broken = xml.replace(
            r#"<cbc:PayableAmount currencyID="EUR">175.50</cbc:PayableAmount>"#,
            r#"<cbc:PayableAmount currencyID="EUR">175.49</cbc:PayableAmount>"#,
        );
        upload(&app, a, &pen, broken)
            .await
            .assert_invalid_messages(&[("files", "invoiceUnbalanced|PayableAmount (BT-115)")]);
        upload(&app, a, &pen, xml).await.assert_redirect();
    }
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 2);
        Ok(())
    })
    .await
}

/// The proposal of `document` as `actor` sees it.
async fn proposal(app: &Application, a: VerenigingId, actor: &User, document: impl std::fmt::Display) -> Value {
    app.get(format!("/boekingen/nieuw?document={document}"))
        .acting_as(actor)
        .with_session(session(a))
        .await
        .assert_inertia()
        .prop("document.purchase")
        .cloned()
        .expect("a proposal")
}

/// Posts the proposal of `document` as `actor`, with `cost` on every line that names no account.
async fn book(
    app: &Application,
    a: VerenigingId,
    actor: &User,
    document: impl std::fmt::Display,
) -> laravel::Result<TestResponse> {
    let cost = number(a, "4090").await?;
    let mut form = proposal(app, a, actor, &document).await["form"].clone();
    for line in form["lines"].as_array_mut().expect("lines") {
        if line["account"].is_null() {
            line["account"] = json!(cost);
        }
    }
    form["document"] = json!(document.to_string());
    Ok(app
        .post("/boekingen")
        .acting_as(actor)
        .with_session(session(a))
        .json(form)
        .await)
}

async fn first_document(a: VerenigingId) -> laravel::Result<app::models::DocumentId> {
    a.scope(async || Ok(Document::query().order_by(Document::id).first_or_fail().await?.id))
        .await
}

// NOTE: #1192 (2026-12-20): the seller becomes a relatie when the purchase is booked, once, and the
// next invoice of the seller proposes it (#973: sources fill in the relatie themselves).
#[laravel::test]
async fn booking_an_e_invoice_adds_its_seller_once_and_names_it(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    upload(&app, a, &pen, invoice("F-1", None)).await.assert_redirect();
    let document = first_document(a).await?;

    book(&app, a, &pen, document).await?.assert_redirect_to("/boekingen");
    let crediteuren = number(a, "1400").await?;
    let relatie = a
        .scope(async || {
            let relaties = Relatie::query().get().await?;
            assert_eq!(relaties.len(), 1, "the booking adds the seller");
            assert_eq!(relaties[0].decrypt_name().await?, "Drukkerij Voorbeeld B.V.");
            let entry = JournalEntry::query().first_or_fail().await?;
            let named = JournalLine::query()
                .filter(JournalLine::journal_entry_id.eq(entry.id) & JournalLine::account_id.eq(crediteuren))
                .first_or_fail()
                .await?;
            assert_eq!(
                named.relatie_id,
                Some(relaties[0].id),
                "the crediteuren line names the seller"
            );
            assert_eq!(
                Document::query().first_or_fail().await?.journal_entry_id,
                Some(entry.id)
            );
            Ok(relaties[0].id)
        })
        .await?;

    upload(&app, a, &pen, invoice("F-2", None)).await.assert_redirect();
    let second = a
        .scope(async || Ok(Document::query().order_by(Document::id).get().await?[1].id))
        .await?;
    let proposed = proposal(&app, a, &pen, second).await;
    assert_eq!(proposed["form"]["lines"][2]["relatie"], json!(relatie));
    book(&app, a, &pen, second).await?.assert_redirect_to("/boekingen");
    a.scope(async || {
        assert_eq!(Relatie::query().count().await?, 1, "the seller stays one relatie");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_refused_booking_of_an_e_invoice_adds_no_relatie(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    upload(&app, a, &pen, invoice("F-1", None)).await.assert_redirect();
    let document = first_document(a).await?;
    let mut form = proposal(&app, a, &pen, document).await["form"].clone();
    let cost = number(a, "4090").await?;
    form["lines"][0]["account"] = json!(cost);
    form["lines"][1]["account"] = json!(cost);
    // One cent short, so the entry does not balance.
    form["lines"][0]["debit"] = json!(12_099);
    form["document"] = json!(document.to_string());

    app.post("/boekingen")
        .acting_as(&pen)
        .with_session(session(a))
        .json(form)
        .await
        .assert_invalid(&["lines"]);
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 0);
        assert_eq!(Relatie::query().count().await?, 0, "a refused booking adds no relatie");
        Ok(())
    })
    .await
}

#[laravel::test]
async fn a_booker_who_is_not_the_penningmeester_books_an_e_invoice_without_adding_a_relatie(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let booker = a
        .scope(async || {
            let booker = member("bestuurslid").await?;
            give_role(&pen, booker.id, Grant::Bestuur).await?;
            Role::set_may_book(&pen, booker.id, true).await?;
            Ok(booker)
        })
        .await?;
    upload(&app, a, &booker, invoice("F-1", None)).await.assert_redirect();
    let document = first_document(a).await?;

    book(&app, a, &booker, document).await?.assert_redirect_to("/boekingen");
    a.scope(async || {
        assert_eq!(JournalEntry::query().count().await?, 1);
        assert_eq!(
            Relatie::query().count().await?,
            0,
            "only the penningmeester adds a relatie"
        );
        Ok(())
    })
    .await
}

/// A synthetic invoice of 100.00 whose btw is shifted to the buyer: category `category` (AE or
/// K) at 0 %, from a seller with btw identification number `vat_id`, or none.
fn shifted(number: &str, category: &str, vat_id: Option<&str>) -> String {
    let scheme = vat_id.map_or_else(String::new, |id| {
        format!("<cac:PartyTaxScheme><cbc:CompanyID>{id}</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>")
    });
    let tax = format!(
        "<cac:TaxCategory><cbc:ID>{category}</cbc:ID><cbc:Percent>0</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:TaxCategory>"
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"
    xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"
    xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">
  <cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0</cbc:CustomizationID>
  <cbc:ID>{number}</cbc:ID>
  <cbc:IssueDate>2026-11-03</cbc:IssueDate>
  <cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>
  <cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>
  <cac:AccountingSupplierParty><cac:Party>{scheme}
    <cac:PartyLegalEntity><cbc:RegistrationName>Druckerei Beispiel GmbH</cbc:RegistrationName></cac:PartyLegalEntity>
  </cac:Party></cac:AccountingSupplierParty>
  <cac:AccountingCustomerParty><cac:Party>
    <cac:PartyTaxScheme><cbc:CompanyID>NL000000000B01</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>
    <cac:PartyLegalEntity><cbc:RegistrationName>Studievereniging Voorbeeld</cbc:RegistrationName></cac:PartyLegalEntity>
  </cac:Party></cac:AccountingCustomerParty>
  <cac:TaxTotal>
    <cbc:TaxAmount currencyID="EUR">0.00</cbc:TaxAmount>
    <cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">0.00</cbc:TaxAmount>{tax}</cac:TaxSubtotal>
  </cac:TaxTotal>
  <cac:LegalMonetaryTotal>
    <cbc:LineExtensionAmount currencyID="EUR">100.00</cbc:LineExtensionAmount>
    <cbc:TaxExclusiveAmount currencyID="EUR">100.00</cbc:TaxExclusiveAmount>
    <cbc:TaxInclusiveAmount currencyID="EUR">100.00</cbc:TaxInclusiveAmount>
    <cbc:PayableAmount currencyID="EUR">100.00</cbc:PayableAmount>
  </cac:LegalMonetaryTotal>
  <cac:InvoiceLine><cbc:ID>1</cbc:ID><cbc:InvoicedQuantity unitCode="C62">1</cbc:InvoicedQuantity>
    <cbc:LineExtensionAmount currencyID="EUR">100.00</cbc:LineExtensionAmount>
    <cac:Item><cbc:Name>Banner</cbc:Name><cac:ClassifiedTaxCategory><cbc:ID>{category}</cbc:ID><cbc:Percent>0</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:ClassifiedTaxCategory></cac:Item>
    <cac:Price><cbc:PriceAmount currencyID="EUR">100.00</cbc:PriceAmount></cac:Price></cac:InvoiceLine>
</Invoice>
"#
    )
}

// NOTE: Wet OB 1968 art. 1 onder b, art. 12 lid 2 to 5, art. 15 lid 1 onder b and c 2°;
// Belastingdienst, "Verlegde btw aftrekken" (2a), "Aangifte doen van goederen en diensten uit een
// ander EU-land" (4b) and "Btw-aangifte als u diensten afneemt van leveranciers uit landen buiten
// de EU" (4a): the buyer states the shifted btw in its rubriek and deducts it in 5b.
#[laravel::test]
async fn shifted_btw_is_proposed_in_its_rubriek_at_the_general_tariff(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    btw_plichtig(a, &pen).await?;
    let te_betalen = number(a, "1600").await?;
    let voorbelasting = number(a, "1610").await?;
    let crediteuren = number(a, "1400").await?;

    for (index, (category, vat_id, rubriek)) in [
        ("K", Some("DE000000000"), "4b"),
        ("AE", Some("NL000000000B02"), "2a"),
        ("AE", Some("BE0000000000"), "4b"),
        ("AE", Some("EL000000000"), "4b"),
        ("AE", Some("GB000000000"), "4a"),
        ("AE", Some("US000000000"), "4a"),
    ]
    .into_iter()
    .enumerate()
    {
        upload(&app, a, &pen, shifted(&format!("R-{index}"), category, vat_id))
            .await
            .assert_redirect();
        let document = a
            .scope(async || Ok(Document::query().order_by(Document::id).get().await?[index].id))
            .await?;
        let proposed = proposal(&app, a, &pen, document).await;
        let side = |line: &Value| {
            (
                line["account"].clone(),
                line["debit"].clone(),
                line["credit"].clone(),
                line["rubriek"].clone(),
            )
        };
        let lines: Vec<_> = proposed["form"]["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .map(side)
            .collect();
        assert_eq!(proposed["reverseCharge"], json!("proposed"), "{category} {vat_id:?}");
        assert_eq!(
            lines,
            [
                (Value::Null, json!(10_000), Value::Null, json!(rubriek)),
                (json!(te_betalen), Value::Null, json!(2_100), json!(rubriek)),
                (json!(voorbelasting), json!(2_100), Value::Null, json!("5b")),
                (json!(crediteuren), Value::Null, json!(10_000), Value::Null),
            ],
            "{category} {vat_id:?}"
        );
    }

    let first = first_document(a).await?;
    book(&app, a, &pen, first).await?.assert_redirect_to("/boekingen");
    let mut figures = a
        .scope(async || btw_figures(a, date(2026, 11, 1), date(2026, 11, 30)).await)
        .await?
        .into_iter()
        .map(|figure| (figure.rubriek, figure.omzet.get(), figure.btw.get()))
        .collect::<Vec<_>>();
    figures.sort();
    assert_eq!(
        figures,
        [("4b".to_owned(), 10_000, 2_100), ("5b".to_owned(), 0, 2_100)],
        "the acquisition counts in 4b and its btw again in 5b"
    );
    Ok(())
}

#[laravel::test]
async fn shifted_btw_is_left_to_the_penningmeester_when_the_proposal_cannot_tell(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("local")?;
    // Without btw-plicht no rubriek is booked.
    let (a, pen_a) = vereniging(&app, "A").await?;
    upload(&app, a, &pen_a, shifted("R-1", "K", Some("DE000000000")))
        .await
        .assert_redirect();
    // Reverse charge without the seller's btw identification number names no rubriek.
    let (b, pen_b) = vereniging(&app, "B").await?;
    btw_plichtig(b, &pen_b).await?;
    upload(&app, b, &pen_b, shifted("R-2", "AE", None))
        .await
        .assert_redirect();

    for (vereniging, pen) in [(a, &pen_a), (b, &pen_b)] {
        let document = first_document(vereniging).await?;
        let proposed = proposal(&app, vereniging, pen, document).await;
        assert_eq!(proposed["reverseCharge"], json!("open"));
        let lines = proposed["form"]["lines"].as_array().expect("lines");
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|line| line["rubriek"].is_null()));
        assert_eq!(lines[0]["debit"], json!(10_000));
        assert_eq!(lines[1]["credit"], json!(10_000));
    }
    Ok(())
}

// NOTE: EN 16931 BR-CO-16: the amount due is BT-112 − BT-113 + BT-114, so the crediteuren take
// BT-115, the prepaid amount comes off Vooruitbetaalde kosten and the rounding is a line of its own.
#[laravel::test]
async fn a_prepaid_and_a_rounding_amount_make_the_proposal_match_the_amount_due(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let xml = invoice("F-1", None).replace(
        r#"<cbc:PayableAmount currencyID="EUR">175.50</cbc:PayableAmount>"#,
        r#"<cbc:PrepaidAmount currencyID="EUR">50.00</cbc:PrepaidAmount><cbc:PayableRoundingAmount currencyID="EUR">0.50</cbc:PayableRoundingAmount><cbc:PayableAmount currencyID="EUR">126.00</cbc:PayableAmount>"#,
    );
    upload(&app, a, &pen, xml).await.assert_redirect();
    let document = first_document(a).await?;
    let vooruitbetaald = number(a, "1240").await?;
    let crediteuren = number(a, "1400").await?;

    let proposed = proposal(&app, a, &pen, document).await;
    let lines = proposed["form"]["lines"].as_array().expect("lines");
    let tail: Vec<_> = lines[lines.len() - 3..]
        .iter()
        .map(|line| (line["account"].clone(), line["debit"].clone(), line["credit"].clone()))
        .collect();
    assert_eq!(
        tail,
        [
            (Value::Null, json!(50), Value::Null),
            (json!(vooruitbetaald), Value::Null, json!(5_000)),
            (json!(crediteuren), Value::Null, json!(12_600)),
        ]
    );
    book(&app, a, &pen, document).await?.assert_redirect_to("/boekingen");
    a.scope(async || {
        assert_eq!(
            JournalEntry::query().count().await?,
            1,
            "the proposal balances and posts"
        );
        Ok(())
    })
    .await
}

// NOTE: XML 1.0 (Fifth Edition) section 2.8: the XML declaration is optional, so an e-invoice
// without it is kept; other text without a declaration is still no document OpenCash keeps.
#[laravel::test]
async fn an_e_invoice_without_an_xml_declaration_is_kept(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let declared = invoice("F-1", None);
    let bare = declared.split_once("?>\n").expect("a declaration").1.to_owned();

    upload(&app, a, &pen, bare.clone()).await.assert_redirect();
    let document = a.scope(async || Document::query().first_or_fail().await).await?;
    assert_eq!(document.cents.map(|cents| cents.get()), Some(17_550));
    let file = app
        .get(format!("/documenten/{}/bestand", document.id))
        .acting_as(&pen)
        .with_session(session(a))
        .await;
    assert_eq!(file.bytes().as_ref(), bare.as_bytes(), "kept byte for byte");

    let doctype = format!(
        "<!DOCTYPE Invoice [<!ENTITY a \"b\">]>\n{}",
        invoice("F-2", None).split_once("?>\n").expect("a declaration").1
    );
    let undeclared_entity = invoice("F-3", None)
        .split_once("?>\n")
        .expect("a declaration")
        .1
        .replace("<cbc:ID>F-3</cbc:ID>", "<cbc:ID>&x;</cbc:ID>");
    for (bytes, message) in [
        (doctype, "documentOrInvoiceKind"),
        (
            "<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.02\"/>".to_owned(),
            "documentOrInvoiceKind",
        ),
        ("Factuur;Bedrag\nF-4;175,50".to_owned(), "documentOrInvoiceKind"),
        (undeclared_entity, "invoiceKind"),
    ] {
        upload(&app, a, &pen, bytes)
            .await
            .assert_invalid_messages(&[("files", message)]);
    }
    a.scope(async || {
        assert_eq!(Document::query().count().await?, 1);
        Ok(())
    })
    .await?;
    assert!(!stored(&disk).await?.is_empty());
    Ok(())
}
