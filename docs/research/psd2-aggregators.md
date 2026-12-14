<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# PSD2 account access for Dutch associations: aggregator comparison (draft)

Status: **draft research.** The owner decided on 2026-12-14 that bank
data comes in by manual statement upload first; PSD2 is future work and no
aggregator is chosen. The facts below were read from the cited public pages on
2026-12-14; no account was created and no authenticated API was called.
"Unverified" means the claim could not be confirmed at the source, usually
because the coverage page only renders with JavaScript. Re-check every row
before deciding anything.

The question: which provider would let OpenCash read the transactions of a
vereniging's business current account at ING, Rabobank, ABN AMRO, bunq,
ASN/SNS (de Volksbank), Triodos, Qonto, and Knab for comparison, through PSD2 account information
services (AIS), and on whose licence.

The interface standard most of these banks implement is the Berlin Group
NextGenPSD2 XS2A Framework (vendored under
`docs/specs/berlin-group-nextgenpsd2/`, OpenAPI 1.3.16). An aggregator puts
its own API in front of it.

## Two findings that constrain every option

1. **GoCardless Bank Account Data (formerly Nordigen) no longer takes new
   customers.** Its sign-up URL answers "New signups for Bank Account Data
   are currently disabled."
   (<https://bankaccountdata.gocardless.com/new-signups-disabled>). The
   marketing page still says "GoCardless is now part of Mollie"
   (<https://gocardless.com/bank-account-data/>).
2. **Using an aggregator's licence may not be enough for a SaaS.** DNB's Q&A
   says "A licence requirement applies if a party enters into a contract or
   agreement with an account holder", and a third party that has access to
   the user's payment data or security token "is also subject to a licence
   requirement". No licence is needed for a purely technical connection, or
   for processing data an AISP retrieved under the user's own contract with
   that AISP
   (<https://www.dnb.nl/en/sector-information/open-book-supervision/laws-and-eu-regulations/psd2/account-information-services-licence-requirements-in-cases-involving-outsourcing-or-multiple-parties>).
   Who contracts with the vereniging (OpenCash or the aggregator) therefore
   needs legal advice before any choice.

## Consent duration

Delegated Regulation (EU) 2022/2360 inserted Article 10a into the RTS on
strong customer authentication: an AISP renews SCA every 180 days instead
of 90, from 25 July 2023 (<https://eur-lex.europa.eu/eli/reg_del/2022/2360/oj>;
EBA Q&A 2023_6820,
<https://www.eba.europa.eu/single-rule-book-qa/qna/view/publicId/2023_6820>).
Whatever the provider, OpenCash needs a re-consent flow at least every 180
days per bank connection, and a per-bank maximum can be shorter.

## Comparison

"Own licence needed?" asks whether OpenCash could run under the provider's
AISP licence (licence-as-a-service). See finding 2 for the caveat.

| Provider | AISP licence (regulator) | Own licence needed? | Dutch bank coverage (business accounts?) | Consent | Public pricing |
|---|---|---|---|---|---|
| GoCardless Bank Account Data | GoCardless Ltd, FCA 597190; EEA entity unverified (historically Nordigen, Latvia) | No, historically | Moot: closed to new sign-ups | 90 days default; per-bank maximum | Was free; sign-ups disabled |
| Enable Banking | Enable Banking Oy, FIN-FSA (Finland) | No, under a commercial contract | ABN AMRO, ING (incl. Mijn ING Zakelijk), Rabobank, de Volksbank, Triodos documented; bunq, Knab unverified | 180 days default since Oct 2025; per-bank `maximum_consent_validity` | Free mode excludes business use; production on quote |
| Tink (Visa) | Tink AB, Finansinspektionen 44059 (Sweden) | No (Standard) / either (Enterprise) | 2019: ABN AMRO, ING, Rabobank, ASN, RegioBank, SNS, bunq; business accounts Enterprise-only, NL support contradictory | Unverified | On request |
| Yapily | Yapily Connect UAB, Bank of Lithuania LB002045 | No (Yapily Connect) or own | ABN AMRO, Rabobank, bunq, de Volksbank, Knab documented; ING NL and Triodos not found | 180 days (EEA), re-auth endpoint | "Tailored" |
| TrueLayer | TrueLayer (Ireland) Ltd, Central Bank of Ireland C433487 | Unverified for NL data | 2022: 9 NL banks incl. Triodos, SNS, ASN; others unverified | 180 days for EU banks | Not checked |
| Salt Edge | Salt Edge Ltd, FCA 822499 (UK); EU via a "Gateway Partner's" licence | No (Partner Program) | Unverified | Unverified | Not stated |
| Ponto (Isabel Group) | Isabel NV, National Bank of Belgium | Partner models exist; unverified | Isabel's directory lists ABN AMRO, ASN, ING, Knab, Rabobank, RegioBank, SNS, Triodos and bunq (Isabel 6 and Ponto combined) | Renewal "every 6 months" (Nmbrs help) | Per linked account per month; EUR 1 via Nmbrs/Yuki |
| finAPI | finAPI GmbH, BaFin | Yes, or pay a PSD2 fee | NL since 2023; banks unverified | Unverified | Published: B2X EUR 100/month; AIS PSD2 fee EUR 200/month |
| Plaid (EU) | Plaid B.V., **DNB** R179714 | No | 2020: ING, Rabobank, ABN AMRO; others unverified | 180 days; `PENDING_EXPIRATION` webhook | Free: 10 Items limited production; custom: minimum spend may apply |
| Token.io | Token GmbH, BaFin 158595 | No | Claims 89% of NL accounts; banks unverified | Unverified | Not checked |
| Mastercard Open Finance (ex-Aiia) | Aiia, Danish FSA 22030 | No ("Using Mastercard's license") | ABN AMRO, ING, Knab, Rabobank, bunq personal and business; Triodos and de Volksbank personal only (page of 2024-07-01) | Unverified | Not checked |

## Sources per provider

- **GoCardless**: sign-ups disabled
  <https://bankaccountdata.gocardless.com/new-signups-disabled>; licence
  <https://gocardless.com/legal/bank-account-data/>; defaults "90 days of
  transaction history, 90 days of account access"
  <https://docs.gocardless.com/docs/bank-account-data/quickstart-guide.md>.
- **Enable Banking**: licence and the 180-day default
  <https://enablebanking.com/>; Dutch market notes (ING Zakelijk; Rabobank
  "some corporate accounts may require additional signing authority";
  eHerkenning) <https://enablebanking.com/docs/markets/nl/>; the terms
  ("These Terms do not grant any right or license to use the API for any
  business or professional purpose") <https://enablebanking.com/terms>;
  `maximum_consent_validity` <https://enablebanking.com/docs/api/reference/>.
- **Tink**: licence <https://www.tink.com/legal/faq/>; plans and the
  Enterprise-only business product <https://tink.com/pricing>,
  <https://docs.tink.com/resources/business-transactions/introduction-to-business-transactions.md>
  (UK, Portugal and Sweden) against
  <https://docs.tink.com/resources/business-transactions/business-transactions-sdk-reference.md>
  (lists NL); NL banks <https://tink.com/press/tink-abn-amro/>.
- **Yapily**: licence
  <https://www.yapily.com/blog/compliance-regulatory-clarification-open-banking/>;
  licensing models <https://docs.yapily.com/concepts/licensing-and-registration.md>;
  consent <https://docs.yapily.com/concepts/consent-lifecycle.md>; NL
  institution pages under
  <https://docs.yapily.com/institution-configurations/netherlands/>; public
  OpenAPI <https://api.yapily.com/docs/v3/openapi.json> (no licence stated).
- **TrueLayer**: <https://truelayer.com/security/security-at-truelayer/>;
  180 days <https://truelayer.com/enduser_tos>; 2022 coverage
  <https://www.crowdfundinsider.com/2022/01/186191-truelayer-welcomes-5-countries-to-growing-european-open-banking-platform/>.
- **Salt Edge**: <https://www.saltedge.com/partner_program>,
  <https://saltedge.com/pages/dashboard_terms_of_service>.
- **Ponto**: licence <https://myponto.com/en/company/>; pricing
  <https://myponto.com/en/pricing/customer-paying-model/>,
  <https://myponto.com/en/pricing/partner-paying-model/>; in a Dutch
  bookkeeping product
  <https://support.accounting.nmbrs.com/en/settings/bank/ponto-psd2-links>;
  bank directory <https://www.isabel.eu/en/banks>; the API documentation link is to be re-found (the former
  `documentation.isabel.eu/ponto-connect/api` answers 404 on 2026-12-14).
- **finAPI**: <https://www.finapi.io/en/prices/>,
  <https://www.finapi.io/en/finapi-increases-its-presence-in-europe/>.
- **Plaid**: <https://plaid.com/en-gb/pricing/>; consent renewal
  <https://support.plaid.com/hc/en-us/articles/43359270181911-How-does-Open-Banking-consent-renewal-work-in-the-UK-and-Europe>;
  NL launch <https://plaid.com/blog/plaid-in-the-netherlands/>; OpenAPI
  <https://github.com/plaid/plaid-openapi> (no licence file).
- **Token.io**:
  <https://support.token.io/hc/en-us/articles/30231084155417-Do-I-need-to-have-an-AISP-or-PISP-license-to-use-your-service>.
- **Mastercard Open Finance**:
  <https://developer.mastercard.com/open-finance-europe/documentation/unlicensed/aiia-data/production/supported-providers/>,
  <https://developer.mastercard.com/open-finance-europe/documentation/unlicensed/>.
- **Klarna Kosma**: the brand was retired in 2023
  (<https://www.finextra.com/newsarticle/42716/klarna-ditches-open-banking-brand>);
  current availability to small customers unverified.

## Routes without an aggregator

- **Own DNB AISP licence** (service 8, a proportionate regime under article
  2:3a Wft):
  <https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/rekeninginformatiedienst>.
  The statutory decision period is three months from a complete
  application, and DNB says it usually takes longer; there is an
  application fee and yearly supervision costs
  (<https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/duur-vergunningaanvraag/>,
  <https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/kosten-vergunningaanvraag/>).
  After that: eIDAS QWAC and QSealC certificates and onboarding at each
  bank's PSD2 portal (ING <https://developer.ing.com/openbanking/>, Rabobank
  <https://developer.rabobank.nl/overview/account-information>, ABN AMRO
  <https://developer.abnamro.com/api-products/account-information-psd2>).
- **Rabobank Bookkeeping API**: a commercial (non-PSD2) API for bookkeeping
  software on business accounts, presented as needing no PSD2 licence;
  Rabobank only; pricing unverified
  (<https://www.rabobank.nl/en/business/embedded-services/products/accountinformatie/bookkeeping-api>).
- **ABN AMRO Business Account Insight**: business current and savings
  accounts; whether it needs a licence is unverified
  (<https://developer.abnamro.com/api-products/business-account-insight/overview>).
- **Manual import** (CAMT.053 or MT940 statements downloaded by the
  treasurer) needs no licence and no aggregator; OpenCash builds a reader
  only for a bank that publishes its format description
  (`docs/ARCHITECTURE.md` 5).

## Trade-offs (for the owner to weigh)

- Plaid B.V. is the only provider found that is licensed by DNB itself; NL
  business-account coverage is unverified and custom plans may carry a
  minimum spend.
- Ponto is already used by Dutch bookkeeping products, prices per linked
  account and targets business users; its licence is Belgian, passported.
- Mastercard Open Finance is the only source whose table flags NL business
  accounts per bank; Triodos and de Volksbank are personal-only there.
- Enable Banking documents Dutch business flows but its free tier excludes
  business use.
- Tink keeps business accounts Enterprise-only.
- finAPI publishes prices but costs more at small scale with the PSD2 fee.
- An own licence costs months and ongoing supervision.

## Open questions

- Who contracts with the vereniging under each model, and does OpenCash then
  need its own licence (finding 2)? Legal advice needed.
- Current Dutch bank lists, and business or association account support,
  for Enable Banking (bunq, Knab), Tink, TrueLayer, Salt Edge, Plaid, Token
  and finAPI; Yapily for ING NL and Triodos.
- Whether association accounts (vereniging, often with two signatories)
  can grant AIS consent online at each bank, or need extra signing
  authority (Enable Banking mentions this for Rabobank).
- Pricing on request for most providers.
- Whether GoCardless's stop on new sign-ups is permanent.
