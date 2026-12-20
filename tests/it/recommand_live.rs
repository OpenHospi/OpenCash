// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The live check against a Recommand playground team: a synthetic Peppol BIS invoice is sent from
//! a company of the team to itself, then read back through the client code the app uses (inbox,
//! document, mark as read) and read by the e-invoice reader. A playground without such a company gets
//! one with synthetic data, which later runs reuse. It is ignored by default and runs with
//! `scripts/dev/live-checks.sh recommand`; it skips without `RECOMMAND_TEST_JWT`.

use std::time::Duration;

use app::recommand::{self, Access};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::live;

const API: &str = "https://app.recommand.eu/api/v1";

/// The synthetic company the check makes in a playground without one: a made-up KvK number under
/// Peppol scheme 0106 and a made-up btw-nummer, receiving over Peppol.
// NOTE: Recommand OpenAPI, `POST /api/v1/companies`: name, address, postalCode, city and country
// required; `isSmpRecipient` registers it to receive.
fn synthetic_company() -> Value {
    json!({
        "name": "Synthetische Studievereniging OpenCash Live",
        "address": "Synthetischestraat 1",
        "postalCode": "9999 ZZ",
        "city": "Teststad",
        "country": "NL",
        "enterpriseNumberScheme": "0106",
        "enterpriseNumber": "99000001",
        "vatNumber": "NL990000010B01",
        "isSmpRecipient": true,
    })
}

/// The company the invoice goes from and to: its id, its team and the fields the invoice states.
struct Company {
    id: String,
    team: String,
    name: String,
    street: String,
    postal_code: String,
    city: String,
    country: String,
    scheme: String,
    number: String,
    vat: String,
}

impl Company {
    /// Takes the first company of the team that receives over Peppol with an enterprise number and
    /// a VAT number, as `GET /api/v1/companies` lists them.
    fn first(companies: &Value) -> Option<Self> {
        let text = |company: &Value, field: &str| {
            company[field]
                .as_str()
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        companies["companies"].as_array()?.iter().find_map(|company| {
            (company["isSmpRecipient"] == true).then_some(())?;
            Some(Self {
                id: text(company, "id")?,
                team: text(company, "teamId")?,
                name: text(company, "name")?,
                street: text(company, "address")?,
                postal_code: text(company, "postalCode")?,
                city: text(company, "city")?,
                country: text(company, "country")?,
                scheme: text(company, "enterpriseNumberScheme")?,
                number: text(company, "enterpriseNumber")?,
                vat: text(company, "vatNumber")?,
            })
        })
    }

    fn party(&self) -> String {
        let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        format!(
            r#"<cac:Party>
      <cbc:EndpointID schemeID="{scheme}">{number}</cbc:EndpointID>
      <cac:PostalAddress><cbc:StreetName>{street}</cbc:StreetName><cbc:CityName>{city}</cbc:CityName><cbc:PostalZone>{postal}</cbc:PostalZone><cac:Country><cbc:IdentificationCode>{country}</cbc:IdentificationCode></cac:Country></cac:PostalAddress>
      <cac:PartyTaxScheme><cbc:CompanyID>{vat}</cbc:CompanyID><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme></cac:PartyTaxScheme>
      <cac:PartyLegalEntity><cbc:RegistrationName>{name}</cbc:RegistrationName><cbc:CompanyID schemeID="{scheme}">{number}</cbc:CompanyID></cac:PartyLegalEntity>
    </cac:Party>"#,
            scheme = escape(&self.scheme),
            number = escape(&self.number),
            street = escape(&self.street),
            city = escape(&self.city),
            postal = escape(&self.postal_code),
            country = escape(&self.country),
            vat = escape(&self.vat),
            name = escape(&self.name),
        )
    }
}

/// A Peppol BIS Billing 3.0 invoice of € 100 plus 21% btw from `company` to itself, numbered `number`.
// NOTE: Peppol BIS Billing 3.0 and its NL rules (NL-R-002 to NL-R-005, NL-R-007): endpoints, addresses,
// legal ids and a credit transfer; the totals follow EN 16931 BR-CO-10 to BR-CO-16.
fn invoice(company: &Company, number: &str) -> String {
    let party = company.party();
    let category = "<cbc:ID>S</cbc:ID><cbc:Percent>21</cbc:Percent><cac:TaxScheme><cbc:ID>VAT</cbc:ID></cac:TaxScheme>";
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"
    xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"
    xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2">
  <cbc:CustomizationID>urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0</cbc:CustomizationID>
  <cbc:ProfileID>urn:fdc:peppol.eu:2017:poacc:billing:01:1.0</cbc:ProfileID>
  <cbc:ID>{number}</cbc:ID>
  <cbc:IssueDate>2026-12-20</cbc:IssueDate>
  <cbc:DueDate>2027-01-19</cbc:DueDate>
  <cbc:InvoiceTypeCode>380</cbc:InvoiceTypeCode>
  <cbc:DocumentCurrencyCode>EUR</cbc:DocumentCurrencyCode>
  <cbc:BuyerReference>{number}</cbc:BuyerReference>
  <cac:AccountingSupplierParty>{party}</cac:AccountingSupplierParty>
  <cac:AccountingCustomerParty>{party}</cac:AccountingCustomerParty>
  <cac:PaymentMeans><cbc:PaymentMeansCode>30</cbc:PaymentMeansCode><cbc:PaymentID>{number}</cbc:PaymentID>
    <cac:PayeeFinancialAccount><cbc:ID>NL91ABNA0417164300</cbc:ID></cac:PayeeFinancialAccount></cac:PaymentMeans>
  <cac:TaxTotal>
    <cbc:TaxAmount currencyID="EUR">21.00</cbc:TaxAmount>
    <cac:TaxSubtotal><cbc:TaxableAmount currencyID="EUR">100.00</cbc:TaxableAmount><cbc:TaxAmount currencyID="EUR">21.00</cbc:TaxAmount><cac:TaxCategory>{category}</cac:TaxCategory></cac:TaxSubtotal>
  </cac:TaxTotal>
  <cac:LegalMonetaryTotal>
    <cbc:LineExtensionAmount currencyID="EUR">100.00</cbc:LineExtensionAmount>
    <cbc:TaxExclusiveAmount currencyID="EUR">100.00</cbc:TaxExclusiveAmount>
    <cbc:TaxInclusiveAmount currencyID="EUR">121.00</cbc:TaxInclusiveAmount>
    <cbc:PayableAmount currencyID="EUR">121.00</cbc:PayableAmount>
  </cac:LegalMonetaryTotal>
  <cac:InvoiceLine><cbc:ID>1</cbc:ID><cbc:InvoicedQuantity unitCode="C62">1</cbc:InvoicedQuantity>
    <cbc:LineExtensionAmount currencyID="EUR">100.00</cbc:LineExtensionAmount>
    <cac:Item><cbc:Name>Synthetisch drukwerk</cbc:Name><cac:ClassifiedTaxCategory>{category}</cac:ClassifiedTaxCategory></cac:Item>
    <cac:Price><cbc:PriceAmount currencyID="EUR">100.00</cbc:PriceAmount></cac:Price></cac:InvoiceLine>
</Invoice>
"#
    )
}

/// Answers the JSON of a successful call, or fails the check with Recommand's status and body.
async fn answered(request: client::PendingRequest) -> Value {
    let response = request.await.expect("Recommand answers");
    assert!(
        response.successful(),
        "Recommand answered {}: {}",
        response.status(),
        response.text()
    );
    response.json().expect("Recommand answers JSON")
}

// NOTE: Recommand docs, "Playground", "Receiving documents" and the API reference, "Send
// Document": a raw XML invoice to a company of the same playground is delivered in simulation.
#[laravel::test]
#[ignore = "live Recommand playground; run with scripts/dev/live-checks.sh recommand"]
async fn an_invoice_sent_in_the_playground_comes_back_through_the_app_client(_app: Application) -> laravel::Result<()> {
    let Some(jwt) = live::required(&live::keys().recommand_test_jwt, "RECOMMAND_TEST_JWT") else {
        return Ok(());
    };
    let playground = answered(client::get(format!("{API}/playgrounds/current")).token(jwt)).await;
    assert_eq!(
        playground["playground"]["isPlayground"], true,
        "the key belongs to no playground team"
    );
    let mut companies = answered(client::get(format!("{API}/companies")).token(jwt)).await;
    if Company::first(&companies).is_none() {
        let created = answered(
            client::post(format!("{API}/companies"))
                .token(jwt)
                .json(synthetic_company()),
        )
        .await;
        eprintln!("created the synthetic company {}", created["company"]["id"]);
        companies = answered(client::get(format!("{API}/companies")).token(jwt)).await;
    }
    let company = Company::first(&companies).expect("the playground holds a company that receives over Peppol");
    // NOTE: Recommand OpenAPI, `Company.isVerified`: an authorised representative completes the
    // identity check before the company exchanges documents; `POST /api/v1/companies/{id}/verify`
    // starts it and returns the form's URL, which a person opens.
    let verified = companies["companies"]
        .as_array()
        .and_then(|all| all.iter().find(|listed| listed["id"] == company.id.as_str()))
        .is_some_and(|listed| listed["isVerified"] == true);
    if !verified {
        let session = answered(
            client::post(format!("{API}/companies/{}/verify", company.id))
                .token(jwt)
                .json(json!({})),
        )
        .await;
        eprintln!(
            "skipped: company {} is not verified; complete the check at {}",
            company.id, session["verificationUrl"]
        );
        return Ok(());
    }
    let number = format!("OC-LIVE-{}", laravel::now().timestamp().as_second());
    let sent = answered(
        client::post(format!("{API}/{}/send", company.id))
            .token(jwt)
            .header("Idempotency-Key", number.as_str())
            .json(json!({
                "recipient": format!("{}:{}", company.scheme, company.number),
                "documentType": "xml",
                "document": invoice(&company, &number),
            })),
    )
    .await;
    eprintln!("sent {} as {}", number, sent["id"]);

    // The app's client from here on, with the key in its own team.
    let access = Access::new(jwt.to_owned(), company.team.clone());
    let mut found = None;
    for _ in 0..30 {
        for received in recommand::inbox(&access).await? {
            if received.kind != "invoice" {
                continue;
            }
            let xml = recommand::xml(&access, &received.id).await?;
            if String::from_utf8_lossy(&xml).contains(&number) {
                found = Some((received, xml));
                break;
            }
        }
        if found.is_some() {
            break;
        }
        laravel::task::sleep(Duration::from_secs(2)).await;
    }
    let (received, xml) = found.expect("the invoice reached the inbox within a minute");

    let read = opencash_ubl::read(&xml).expect("the e-invoice reader reads what Recommand delivers");
    assert_eq!(read.number, number);
    assert_eq!(read.net.get(), 10_000);
    assert_eq!(read.vat.get(), 2_100);
    assert_eq!(read.payable.get(), 12_100);
    assert_eq!(read.seller.vat_id.as_deref(), Some(company.vat.as_str()));
    recommand::mark_read(&access, &received.id).await?;
    assert!(
        recommand::inbox(&access)
            .await?
            .iter()
            .all(|left| left.id != received.id),
        "a document marked read stays in the inbox"
    );

    Ok(())
}
