// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Received e-invoices (UBL) kept as documents, with the purchase booking OpenCash proposes.

use app::models::{BtwPlicht, BtwStatus, Document, Grant, JournalEntry, Relatie, User, VerenigingId};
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
        .equals("inbox.0.preview", Value::Null);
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
        let relaties = Relatie::query().get().await?;
        assert_eq!(relaties.len(), 1, "the seller becomes a relatie");
        assert_eq!(relaties[0].decrypt_name().await?, "Drukkerij Voorbeeld B.V.");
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
    let (document, relatie) = a
        .scope(async || {
            Ok((
                Document::query().first_or_fail().await?.id,
                Relatie::query().first_or_fail().await?.id,
            ))
        })
        .await?;
    let voorbelasting = number(a, "1610").await?;
    let crediteuren = number(a, "1400").await?;
    let line =
        |account: Option<_>, debit: Option<i64>, credit: Option<i64>, rubriek: Option<&str>, relatie: Option<_>| {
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
        .equals("document.purchase.reverseCharge", false)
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
                line(Some(crediteuren), None, Some(17_550), None, Some(relatie)),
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
        assert_eq!(Relatie::query().count().await?, 1, "the seller is one relatie");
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
async fn only_bookers_upload_an_e_invoice_and_only_the_penningmeester_adds_its_seller(
    app: Application,
) -> laravel::Result<()> {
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

// NOTE: PASR NL §6 (Dutch Peppol Authority): a receiver in the Netherlands accepts SI-UBL 2.0
// (NLCIUS) and Peppol BIS Billing 3.0 alike, so the upload takes both and refuses either unbalanced.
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
