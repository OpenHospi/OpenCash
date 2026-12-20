<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# PSD2 account information for OpenCash: provider research

Date: 2026-12-16, with facts from a first comparison of 2026-12-14 folded in and marked with that date. This file is the evidence behind the PSD2 bank link. The owner chose Ponto Connect on 2026-12-16, with each vereniging contracting and paying Ponto itself: `docs/ARCHITECTURE.md` 5.2 records the design, and 4.2 the exception from the post-quantum rule for this link.

Scope: read-only account information (AIS) for Dutch verenigingen, with no AISP licence for OpenCash itself. Every claim carries its source. Where a source could not be read or a figure sits behind a sales call, the text says so.

Most Dutch banks implement the Berlin Group NextGenPSD2 XS2A Framework (vendored under `docs/specs/berlin-group-nextgenpsd2/`, OpenAPI 1.3.16). A provider puts its own API in front of it, so OpenCash talks to the provider's API, never to the banks directly.

## 1. The legal model

### 1.1 What DNB says

DNB's Q&A "Vergunningplicht in relatie tot samenwerking en uitbesteding bij rekeninginformatiedienstverlening" (12 November 2019) settles the question for the Netherlands:
<https://www.dnb.nl/voor-de-sector/open-boek-toezicht/wet-regelgeving/psd2/vergunningplicht-in-relatie-tot-samenwerking-en-uitbesteding-bij-rekeninginformatiedienstverlening/>

- Answer 1: "Er is sprake van een vergunningplicht indien een partij een overeenkomst sluit met een rekeninghouder voor het verrichten van een rekeninginformatiedienst." The party that contracts with the account holder for AIS needs the licence.
- Answer 2: retrieval may be outsourced to a party without a licence only if that party "géén zicht heeft of kan hebben op de persoonlijke beveiligingsgegevens" (a technical service provider).
- Answer 3: a third party without a licence may process the retrieved data. The user can give the AISP GDPR consent "de gegevens aan een derde partij toe te zenden", and the processing party "valt buiten de reikwijdte van PSD2 en dus niet vergunningplichtig". Condition: "de betaaldienstgebruiker [moet] een zelfstandige overeenkomst voor het verlenen van rekeninginformatiediensten [hebben] afgesloten met de andere rekeninginformatiedienstverlener".

The EBA reads PSD2 the same way: an AISP may pass the consolidated data to a third party with the user's explicit consent (EBA Opinion EBA-Op-2022-06 on the PSD2 review, <https://www.eba.europa.eu/sites/default/files/document_library/Publications/Opinions/2022/Opinion%20od%20PSD2%20review%20(EBA-Op-2022-06)/1036016/EBA's%20response%20to%20the%20Call%20for%20advice%20on%20the%20review%20of%20PSD2.pdf>).

DNB also states that AIS (service 8) needs a licence with no exemption for small providers (<https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/rekeninginformatiedienst/>, <https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/vrijstelling-vergunningplicht/>; seen in search results, the pages were not fetched in full).

### 1.2 The three models and what each asks of OpenCash

| Model | How it works | What OpenCash must do | Verdict |
|---|---|---|---|
| **A. End user contracts with the AISP** (DNB answer 3) | The vereniging accepts the AISP's AIS terms in the AISP's own screen, gives consent at its bank, and tells the AISP to send the data to OpenCash. OpenCash only processes. | A commercial contract and a DPA with the AISP. No DNB licence, no DNB notification, no agent registration. | Fits. Ponto (both pricing models) and Enable Banking work this way. |
| **B. OpenCash as agent of a licensed AISP** | OpenCash provides AIS on the AISP's behalf. The AISP's home regulator registers OpenCash as its agent, and for a foreign AISP the agent is passported into the Netherlands. | Agent registration through the AISP, fit-and-proper checks, agent obligations; OpenCash appears in the EBA register. Salt Edge's UK delegated model is this form: the app provider "has been accordingly registered by the FCA" as Salt Edge's agent (<https://www.saltedge.com/enduser_ais.pdf>). Tink has four registered agents and Powens 31 (EBA register query, see 1.3). | Too heavy for a volunteer team; avoid. |
| **C. "Licence as a service" with OpenCash contracting the user** | OpenCash sells AIS under its own terms while relying on someone else's licence. | DNB answer 1 makes the contracting party licensable, so this only works if it is really model A or B underneath. | Not usable as such; check every provider contract maps to A. |

GDPR roles in model A (my reading, to confirm in each provider's DPA): the AISP is a controller for the AIS it provides under PSD2 art. 67 and its own end-user terms; the vereniging is controller of its bookkeeping; OpenCash is the vereniging's processor (its verwerkersovereenkomst) and receives the data on the vereniging's instruction. The AISP then becomes an entry in OpenCash's sub-processor list only if the contract makes it OpenCash's processor for part of the work; ask each provider which role its DPA assumes.

### 1.3 Licences in the EBA register

Queried live on 2026-12-16 through the EBA register's own search API (`https://euclid.eba.europa.eu/register/api/search/entities`, the back end of <https://euclid.eba.europa.eu/register/pir/search>). PS_080 is "8. Account information services", PS_070 "7. Payment initiation services" (EBA register metadata, `https://euclid.eba.europa.eu/register/pir-api/metadata`).

| Provider entity | Type, regulator, number | Authorised | AIS passported to NL |
|---|---|---|---|
| Isabel NV (Ponto) | payment institution, NBB (BE), 0455.530.509 | 2019-02-19 | yes (PS_070, PS_080) |
| Enable Banking Oy | registered AISP, FIN-FSA (FI), 29884997 | 2020-06-12 | yes (PS_080) |
| Tink AB | payment institution, Finansinspektionen (SE), 44059 | 2019-07-05 | yes |
| Tink Germany GmbH | payment institution, BaFin, 152149 | 2019-03-01 | yes |
| TrueLayer (Ireland) Limited | payment institution, CBI, C433487 | 2021-07-28 | yes |
| Yapily Connect UAB | payment institution, Bank of Lithuania, LB002045 | 2020-12-23 | passport recorded only as "EU" |
| finAPI GmbH | payment institution, BaFin, 151548 | 2019-01-22 | yes |
| Plaid, B.V. | payment institution, DNB, R179714 | 2021-03-17 | home NL |
| GoCardless SAS | payment institution, ACPR (FR), 834422180 | 2019-06-06 | yes |
| SIA "Nordigen Solutions" | AIS, FCMC (LV) | 2020-07-27, withdrawn 2023-05-10 | withdrawn |
| fino run GmbH (Salt Edge's likely EU gateway, unconfirmed) | payment institution, BaFin | 2019-07-09 | yes |
| Bizcuit Payments B.V. | payment institution, DNB, R161341 | 2019-11-16 | home NL |
| Powens | payment institution, ACPR | 2018-03-29 | yes |
| MoneyBird Third Party Provider B.V. | payment institution, DNB, R205766 | 2026-09-28 | home NL |
| Salt Edge | no entry found | | |

Notes:
- Salt Edge has no EEA entity in the register. Salt Edge Limited is FCA-registered (822499) and its delegated terms are UK-only (<https://www.saltedge.com/enduser_ais.pdf>). For EEA accounts its terms say "Your contracting party is Salt Edge Limited" while the service relies on an unnamed "Gateway Partner" licensed by a national authority (<https://www.saltedge.com/pages/fino_ais_terms>). That gateway could not be identified from Salt Edge's pages.
- Moneybird, the reference the owner gave, now holds its own DNB licence for AIS and PIS since 2026-09-28. Whether it is leaving Ponto is not stated anywhere I found; it shows that a large Dutch package decided the licence was worth having at its volume.

### 1.4 An own AISP licence

Read 2026-12-14. AIS is payment service 8, under a proportionate regime in article 2:3a Wft (<https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/rekeninginformatiedienst>). The statutory decision period is three months from a complete application, and DNB says it usually takes longer; there is an application fee and a yearly supervision cost (<https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/duur-vergunningaanvraag/>, <https://www.dnb.nl/voor-de-sector/open-boek-toezicht/sectoren/betaalinstellingen/vergunningaanvraag-betaaldiensten-overzichtspagina/kosten-vergunningaanvraag/>). After the licence come eIDAS QWAC and QSealC certificates and onboarding at each bank's PSD2 portal (ING <https://developer.ing.com/openbanking/>, Rabobank <https://developer.rabobank.nl/overview/account-information>, ABN AMRO <https://developer.abnamro.com/api-products/account-information-psd2>). This costs months and ongoing supervision, which is why the research looks for model A.

## 2. The providers

### 2.1 Summary table

| | Ponto (Isabel) | Enable Banking | Salt Edge | GoCardless BAD | Tink | TrueLayer | Yapily | finAPI | Plaid EU | Bizcuit |
|---|---|---|---|---|---|---|---|---|---|---|
| Open to new customers | yes | yes | yes | **no** | yes | yes | yes | yes | yes | yes (sales) |
| Model A available | yes | yes | EEA via unnamed gateway | n/a | Standard plan on Tink's licence | unverified | unverified | unverified | unverified | unverified |
| NL business accounts verified | partly | **yes, all target banks** | no | n/a | **Standard is personal only** | no | no | no | no | partly |
| Public price | no (third party: about EUR 4/account/month end-user) | no (quote, monthly minimum) | no | n/a | no | no | no | no (page 404) | no | no |
| Background sync | Ponto syncs 4x/day itself | OpenCash polls, about 4x/day | 1 automatic fetch/day | n/a | | | | | | |
| AIS webhooks | yes (Ponto Connect) | no (payments only) | yes (callbacks) | | | | | | | |
| Hybrid PQ TLS on API host (tested) | **no** (X25519) | **yes** | yes | yes | **no** | yes | yes | yes | yes | not tested |
| Owner | Isabel NV, Belgian banks | Finnish company | Salt Edge Inc. (Canada), UK subsidiary | Mollie (since 2026-09-01) | Visa (US) | UK group | UK group | German | US | Dutch |

The PQ column comes from `openssl s_client -groups X25519MLKEM768:X25519` (OpenSSL 4.1.1) against each API host on 2026-12-16: api.myponto.com, api.ibanity.com and api.tink.com negotiated X25519 only; api.myponto.com refused a handshake offering only X25519MLKEM768. api.enablebanking.com, tilisy.enablebanking.com, www.saltedge.com, api.yapily.com, auth.truelayer.com, live.finapi.io, production.plaid.com and bankaccountdata.gocardless.com negotiated X25519MLKEM768. A host can change this at any time; the check belongs in CI or a startup probe.

### 2.2 Ponto (Isabel Group)

- **Contract and licence.** Isabel NV is a payment institution authorised by the National Bank of Belgium, passported to NL for AIS and PIS (EBA register, 1.3; <https://myponto.com/en/>). Two pricing models: "Partner Paying Model: The application owner (our partner) pays per interaction" and "Customer Paying Model: The end users themselves register directly with Ponto and we charge them based on usage" (<https://myponto.com/en/pricing>). In both, the vereniging becomes a Ponto organisation and gives consent through Ponto, which is model A. Multi-tenant software "must become partners of Ponto and use Ponto Connect" (Ponto docs, Connect integrations page, <https://documentation.myponto.com/developers/connect-integrations>, read from the site's page bundle).
- **Coverage.** Ponto claims "+1,700 European banks in 15 countries" (<https://myponto.com/en/>). Informer says "Vanaf nu kun je elke Nederlandse bank koppelen via de service van Ponto" (<https://www.informer.nl/koppelingen/banken/ponto>). Nmbrs Accounting (formerly Yuki) says Ponto links "more than thirty banks", NL, BE and ES only, no savings accounts, and recommends the banks' own accounting links for ABN AMRO, Rabobank, ING and Knab because those are authorised once and "more stable" (<https://support.accounting.nmbrs.com/en/settings/bank/ponto-psd2-links>). Isabel's bank directory, which combines Isabel 6 and Ponto, listed ABN AMRO, ASN, ING, Knab, Rabobank, RegioBank, SNS, Triodos and bunq on 2026-12-14 (<https://www.isabel.eu/en/banks>). **Not verified:** a bank-by-bank Ponto list for NL with business accounts; Ponto's own bank list page did not render (<https://www.isabel.eu/en/ponto/banks>).
- **Price.** No figures on Ponto's own pages: account information is "a simple monthly subscription per linked account", 14-day free trial, "Tiered pricing model: more accounts, lower price" (<https://myponto.com/en/pricing/customer-paying-model/>, <https://myponto.com/en/pricing/partner-paying-model/>). Third parties: Informer quotes "Ponto vraagt voor deze service € 4 per maand" and itself charges EUR 1 per month per active connection (<https://www.informer.nl/koppelingen/banken/ponto>); Nmbrs charges EUR 1.00 per authorised account per month (Nmbrs page above). The partner price is not public. Free sandbox.
- **Consent.** Reauthorisation every 180 days (Odoo docs, <https://www.odoo.com/documentation/18.0/applications/finance/accounting/bank/bank_synchronization/ponto.html>; Nmbrs page above). The account object carries `authorizationExpirationExpectedAt`, so OpenCash can warn ahead of expiry. EU basis: RTS art. 10a as inserted by Delegated Regulation (EU) 2022/2360 (180 days instead of 90, from 25 July 2023; ELI <https://eur-lex.europa.eu/eli/reg_del/2022/2360/oj>, read 2026-12-14, text also via <https://lawplayer.com/eu/act/32022R2360>; EBA Q&A 2023_6820, <https://www.eba.europa.eu/single-rule-book-qa/qna/view/publicId/2023_6820>). This applies to every provider: a bank's own maximum can be shorter, never longer.
- **Sync.** "Ponto automatically synchronizes all account details and transactions 4 times per day." Manual syncs "must always be created in the presence of the Ponto user" with the user's real IP; faking it may block the integration (Ponto docs, custom integrations page, <https://documentation.myponto.com/developers/custom-integrations>).
- **Transaction data.** Fields documented in the Ponto API reference (read from the docs bundle): `counterpartReference` ("Number representing the counterpart's account"), `counterpartName`, `remittanceInformation` with `remittanceInformationType` structured or unstructured, `valueDate`, `executionDate`, `internalReference` ("Internal resource reference provided by the financial institution"), `endToEndId`, `creditorId`, `mandateId`, `bankTransactionCode`, and a `digest` that "may not be unique if the same transaction happens twice on the same day on the same account and the financial institution does not return a unique internal reference".
- **Webhooks and API.** Ponto Connect webhooks in Isabel's official Ruby SDK: `synchronization.succeededWithoutChange`, `synchronization.failed`, `account.detailsUpdated`, `account.transactionsCreated`, `account.transactionsUpdated`, `account.pendingTransactionsCreated/Updated`, `account.reauthorized`, `integration.accountAdded/accountRevoked/created/revoked`, `organization.blocked/unblocked` (<https://github.com/ibanity/ibanity-ruby/blob/master/lib/ibanity/api/webhooks/ponto_connect.rb>). OAuth 2 authorization code with PKCE and refresh tokens, plus a TLS client certificate on every call (`ssl_client_cert` in <https://github.com/ibanity/ibanity-ruby/blob/master/lib/ibanity/client.rb>, token flow in `lib/ibanity/api/ponto_connect/token.rb`). Official SDKs: Ruby, Java, .NET, Elixir (<https://github.com/ibanity>); no Rust, plain JSON:API REST works.
- **Data location, DPA, ownership.** Isabel was founded by and (per a 2012 document) owned by Belfius, BNP Paribas Fortis, ING and KBC (<https://www.isabel.eu/content/dam/isabel6/contrib6/documents/en-US/20121128%20Isabel%20new%20phase%20existence_EN.pdf>, <https://newsroom.kbc.com/four-major-banks-and-isabel-group-join-forces-to-streamline-business-services-with-kube>). EU owner, no US parent found. **Not verified:** hosting location, DPA, sub-processor list.
- **Track record.** Used by Dutch accounting packages: Informer, Nmbrs Accounting, Odoo, onFact (pages above).

### 2.3 Enable Banking

- **Contract and licence.** Enable Banking Oy is a registered AISP under FIN-FSA, passported to NL (EBA register). The end user sees Enable Banking's terms page before the bank, because "we must ensure that end users (PSUs) are fully aware of the service they are using" (<https://enablebanking.com/docs/faq/>). Its API terms say production calls rely "on Enable Banking acting as an authorised AISP" and that end users are governed by separate end-user terms (<https://enablebanking.com/terms>). That is model A. The end-user terms at <https://tilisy.enablebanking.com/terms> did not render, so their exact wording is **not verified**.
- **Coverage (verified).** The public bank list (<https://enablebanking.com/api/aspsps>, backing <https://enablebanking.com/open-banking-apis>) lists for NL, out of beta, with both business and personal: ABN AMRO, ING, Rabobank, ASN Bank, SNS Bank, Regio Bank, Triodos Bank, Knab, bunq, Revolut, plus ING Wholesale Banking (business), Van Lanschot, N26, Wise, PayPal. Maximum consent 180 days for all of these. Enable Banking's Dutch market notes (read 2026-12-14) cover ING's business channel (Mijn ING Zakelijk), eHerkenning, and Rabobank, where "some corporate accounts may require additional signing authority" (<https://enablebanking.com/docs/markets/nl/>).
- **Price.** "Our pricing is volume based ... There is a minimum invoicing per month which includes a certain amount of accounts and payments" (FAQ). A "Get a Quote" form exists (<https://enablebanking.com/blog/2026/04/08/enable-banking-changelogmarch-2026>). The free restricted mode (linking your own accounts) is "for evaluation or personal use. Business use is not licensed" (<https://enablebanking.com/terms>). **Not verified:** any figure, the minimum.
- **Background access.** "many ASPSPs have the limit of 4 times a day for data fetches when PSU (i.e. the end-user) is not online"; scheduled fetches send no PSU headers (FAQ). Enable Banking does not store the data: it "does not store, cache, or process data for any purpose other than delivering it to the application" (FAQ). OpenCash polls.
- **Transaction data.** API reference fields: `entry_reference`, `creditor` and `debtor` with name, `creditor_account.iban`, `debtor_account.iban`, `remittance_information` (array), `reference_number` (structured), `booking_date`, `value_date`, `transaction_date`, `credit_debit_indicator`, `status` (BOOK or PDNG), `bank_transaction_code`, `balance_after_transaction` (<https://enablebanking.com/docs/api/reference/>). FAQ: unique ids are "provided for the majority of ASPSPs in the entry_reference field", stable per account but not globally unique, reliable for booked transactions only; `transaction_id` must not be used as a unique reference.
- **Webhooks and API.** Webhooks exist for payment status only; nothing for AIS (API reference). Plain REST; the app authenticates with a JWT signed by its own key, no client certificate. Samples on GitHub (<https://github.com/enablebanking/enablebanking-api-samples>); no Rust SDK, none needed.
- **Data location, DPA.** ISMS based on ISO/IEC 27001:2022, data stored with a cloud provider (<https://enablebanking.com/docs/isms/information-security-policy/>). **Not verified:** hosting provider and region, DPA, sub-processors, ownership. Liability cap in the free API terms: EUR 100 (<https://enablebanking.com/terms>); the paid contract will differ.

### 2.4 Salt Edge

- Partner Program for firms with no PSD2 licence: "Sign the agreement with Salt Edge" (<https://www.saltedge.com/products/account_information/partner_program>). Docs: partners use the APIs "under their License", and partner connections show "via ... `Salt Edge` if the Client uses Salt Edge's License" (<https://docs.saltedge.com/v6/>).
- Licence gap for NL: see 1.3. A UK FCA registration does not passport into the EEA; the EEA route rests on an unnamed gateway partner.
- Limits: one automatic fetch per day per end user (<https://docs.saltedge.com/account_information/v5/>, seen in search results). Callbacks signed or over mutual TLS (<https://docs.saltedge.com/v6/>). Price not public.
- Hybrid PQ TLS on www.saltedge.com: yes. Owner: Salt Edge Inc. (Canada) (<https://www.saltedge.com/legal/terms_of_service>).

### 2.5 GoCardless Bank Account Data (formerly Nordigen)

Closed to new customers: "New signups for Bank Account Data are currently disabled" (<https://bankaccountdata.gocardless.com/new-signups-disabled>). Actual Budget's docs date the stop to July 2025 (<https://actualbudget.org/docs/advanced/bank-sync/gocardless/>). GoCardless is now part of Mollie, completed 1 September 2026 (<https://mollie.com/news/mollie-and-gocardless>, <https://fintech.global/2026/09/01/mollie-completes-gocardless-acquisition-to-expand-payments-offering/>). Nordigen's own Latvian authorisation was withdrawn on 2023-05-10 (EBA register). Not an option. Worth watching: Mollie's DNB EMI licence now lists AIS (PS_080) as well (EBA register), so Mollie may offer AIS to its merchants later; nothing announced was found.

### 2.6 Tink (Visa)

Pricing page: Standard plan covers "current, savings, and credit card accounts (personal accounts only)" on "Tink's license"; Enterprise is "Tink or your own license" with custom pricing; prices only for existing customers (<https://tink.com/pricing/>). Business accounts therefore need Enterprise. US-owned (Visa), so the CLOUD Act applies to the parent. API host negotiates X25519 only. Tink's NL bank list dates from a 2019 press release: ABN AMRO, ING, Rabobank, ASN, RegioBank, SNS and bunq (<https://tink.com/press/tink-abn-amro/>).

### 2.7 TrueLayer, Yapily, finAPI, Plaid EU

- **TrueLayer:** Irish entity passported to NL (EBA). Data API still documented (<https://docs.truelayer.com/docs/data-api-basics>); end-user terms mention 180-day re-authentication for EU banks (<https://truelayer.com/en-ie/enduser_tos>). Pricing page 404. Positioning is payments first. Its 2022 coverage named 9 NL banks, Triodos, SNS and ASN among them (<https://www.crowdfundinsider.com/2022/01/186191-truelayer-welcomes-5-countries-to-growing-european-open-banking-platform/>, 3P).
- **Yapily:** pricing on request only; "Yapily Connect UAB is regulated by the Bank of Lithuania"; Yapily Ltd itself is not regulated (<https://www.yapily.com/pricing>). Passport recorded as "EU" only. Its NL institution pages (read 2026-12-14) document ABN AMRO, Rabobank, bunq, de Volksbank and Knab; ING NL and Triodos were not found (<https://docs.yapily.com/institution-configurations/netherlands/>).
- **finAPI:** BaFin payment institution passported to NL (EBA). On 2026-12-14 its price page listed B2X at EUR 100 a month plus an AIS PSD2 fee of EUR 200 a month (<https://www.finapi.io/en/prices/>); on 2026-12-16 the page answered 404. Not researched further.
- **Plaid:** Plaid B.V. holds a DNB licence (EBA). NL launch with ING, Rabobank and ABN AMRO in 2020 (<https://plaid.com/blog/plaid-in-the-netherlands/>). Consent renews every 180 days, announced by a `PENDING_EXPIRATION` webhook (<https://support.plaid.com/hc/en-us/articles/43359270181911-How-does-Open-Banking-consent-renewal-work-in-the-UK-and-Europe>). The free plan allows 10 Items in limited production; custom plans may carry a minimum spend (<https://plaid.com/en-gb/pricing/>, read 2026-12-14). Business account coverage per bank not found; US parent.

None of these four showed a model-A contract, NL business coverage or a public price in the sources read.

Three more providers appeared only in the comparison of 2026-12-14:

- **Mastercard Open Finance (formerly Aiia):** licensed by the Danish FSA (22030); unlicensed clients use "Mastercard's license". Its supported-providers page (dated 2024-07-01) is the only source found that flags NL business accounts per bank: ABN AMRO, ING, Knab, Rabobank and bunq for personal and business, Triodos and de Volksbank personal only (<https://developer.mastercard.com/open-finance-europe/documentation/unlicensed/aiia-data/production/supported-providers/>, <https://developer.mastercard.com/open-finance-europe/documentation/unlicensed/>). Consent period and price not found.
- **Token.io:** Token GmbH, BaFin 158595; clients need no own licence; claims 89% of NL accounts without a bank list (<https://support.token.io/hc/en-us/articles/30231084155417-Do-I-need-to-have-an-AISP-or-PISP-license-to-use-your-service>).
- **Klarna Kosma:** the brand was retired in 2023 (<https://www.finextra.com/newsarticle/42716/klarna-ditches-open-banking-brand>, 3P).

### 2.8 Dutch specialists and the banks' own accounting links

- **Bizcuit** (Bizcuit Payments B.V., DNB licence 2019, EBA). Offers PSD2 links plus "premium" links with Rabobank and bunq that avoid the 180-day renewal (<https://www.accountancyvanmorgen.nl/2026/01/26/partner-bizcuit-eenvoudig-bankrekeningen-koppelen-met-twinfield-exact-online-en-snelstart/>, vendor content). Whether it offers an API and model A to software vendors, and at what price, is **not verified**.
- **Bank accounting links (not PSD2).** Rabobank's BoekhoudKoppeling API: "Voor de integratie is geen PSD2-licentie nodig", partners sign a cooperation agreement after an intake, end users of Rabo Business Banking pay EUR 2.00 per linked account per month (<https://www.rabobank.nl/bedrijven/embedded-services/producten/accountinformatie/boekhoudkoppeling>, <https://www.rabobank.nl/bedrijven/betalen/online-bankieren/rabo-boekhoudkoppeling>; seen in search results, rabobank.nl refused automated fetches). Only a wettelijk vertegenwoordiger can grant access to a business account, and Rabo Business Banking Pro needs the role Eigenaar or BeheerderPlus (<https://www.rabobank.nl/bedrijven/service/online-bankieren/rekeningen-koppelen-aan-boekhoudpakket>, search result). ABN AMRO's Business Account Insight API is separate from its PSD2 API and open to "a third party providing bank connectivity services"; it notes that "PSD2 transaction data shows only aggregated amounts for batch payments" (<https://developer.abnamro.com/api-products/business-account-insight>, search result). ING's accounting link is a customer agreement producing a daily file of booked transactions without reservations (<https://assets.ing.com/m/9180c9a419d2d20a/original/Algemene-Voorwaarden-Koppeling-Boekhoudpakket-01102020.pdf>, search result). These links explain why Rabobank and ABN AMRO business accounts are known pain points over PSD2: the banks push software vendors to their own paid feeds, and only a legal representative can consent. Each is a separate contract per bank, so they are a later supplement, not a first step.

## 3. Fit with OpenCash's design

| Requirement | Ponto Connect | Enable Banking |
|---|---|---|
| Background sync while nobody is signed in | Yes. Ponto syncs 4x/day itself; OpenCash reads results after an `account.transactionsCreated` webhook or on a schedule. OpenCash must never create a manual sync without the user present. | Yes. OpenCash's scheduled job fetches without PSU headers, at most about 4x/day per account (bank limit); a queued job per vereniging fits `queues-and-workflows`. |
| Each vereniging connects its own account | Each vereniging becomes a Ponto organisation and authorises the OpenCash integration (OAuth redirect from OpenCash). One extra account to create at Ponto. | Each vereniging starts a session through Enable Banking's redirect; no account at Enable Banking. |
| Per-vereniging encrypted credentials | Store the Ponto refresh token per vereniging under the tenant data key; the TLS client certificate and client secret are platform secrets in OpenBao. | Store the session id and account uids per vereniging under the tenant key; the app's JWT signing key is a platform secret in OpenBao. |
| Consent expiry | 180 days; `authorizationExpirationExpectedAt` and the `account.reauthorized` webhook let OpenCash remind the penningmeester. | 180 days for the NL banks (`maximum_consent_validity`); OpenCash tracks `valid_until` of the session and reminds. |
| Lines into "Te verwerken" and dedup against camt.053 | Ids: `internalReference` (bank's own), `digest` fallback. | Id: `entry_reference` (stable per account). |
| Post-quantum TLS on the client connection | No: X25519 only today. | Yes: X25519MLKEM768 today. |

Dedup needs care whatever the provider. `docs/ARCHITECTURE.md` section 5 keys a line on "de referentie van de bank waar die er is, anders een afgeleide sleutel uit rekening, datums, bedrag, tegenpartij en omschrijving plus een volgnummer". No source shows that the PSD2 id (`entry_reference`, `internalReference`) equals the camt.053 `AcctSvcrRef` for the same booking at a given bank, and descriptions differ between channels (PSD2 batch bookings are aggregated at ABN AMRO, see 2.8). Matching a PSD2 line to an uploaded camt.053 line of the same account therefore needs its own rule, checked per bank against real exports. This is a design question for the bank-import issue, not a provider choice.

Post-quantum: `post-quantum-required.md` makes hybrid TLS a hard requirement. Ponto's and Tink's APIs cannot meet it for the outbound leg today. Whether the requirement covers outbound client connections to a third party is an owner decision; the bank data on that leg is personal and financial data.

## 4. Recommendation

The research recommended Enable Banking; the owner chose Ponto on 2026-12-16, in the customer-paying model, and accepted its classical TLS (`docs/ARCHITECTURE.md` 4.2, 5.2). The reasoning below is the record of the comparison.

**First choice: Enable Banking.** It is the only provider where every target bank, business accounts included, is confirmed from the provider's own data; it runs model A, so OpenCash needs no licence or DNB step; its API is plain REST with a JWT, which suits a Rust client and a small team; it negotiates X25519MLKEM768 today; it is an EU company with no US parent found.

**Fallback: Ponto (Isabel).** EU, bank-owned, proven with Dutch accounting packages, model A, and it syncs and sends webhooks by itself, which is the better design for background sync. Against it: X25519 only on its API today, an extra Ponto account per vereniging, a client certificate to manage, and Nmbrs' remark that the banks' own links are more stable for the four big Dutch banks.

Excluded: GoCardless (closed), Salt Edge (no EEA licence of its own in the register), Tink Standard (personal accounts only). TrueLayer, Yapily, finAPI and Plaid showed nothing that beats the two above for this use.

### What still holds under the chosen model

- OpenCash files no DNB application or notification under model A (DNB Q&A answers 1 and 3), and accepts no agent arrangement.
- Ponto's DPA decides whether Ponto joins OpenCash's sub-processor list (1.2); the verwerkersovereenkomst and privacy notice follow that role (`docs/legal/`).

### Cost at 3, 50 and 300 verenigingen

No provider publishes a price, so these are bounds, not quotes. Assumption: 1.5 accounts per vereniging (5, 75 and 450 accounts).

| Verenigingen | Accounts | Ponto, customer pays (third-party EUR 4 per account per month) | Ponto, partner pays (assumed EUR 1 per account per month, the rate Nmbrs and Informer pass on) | Enable Banking |
|---|---|---|---|---|
| 3 | 5 | EUR 0 to OpenCash; about EUR 20/month across the verenigingen | about EUR 5/month | the monthly minimum (unknown) |
| 50 | 75 | EUR 0; about EUR 300/month across them | about EUR 75/month | minimum or volume price (unknown) |
| 300 | 450 | EUR 0; about EUR 1,800/month across them | about EUR 450/month or less with tiering | volume price (unknown) |

The customer-paying model costs OpenCash nothing; each vereniging pays Ponto for its own bank link. The owner chose it on 2026-12-16, and OpenCash names no price but links to Ponto's (`docs/ARCHITECTURE.md` 5.2).

## 5. Not verified

- Every price except the third-party Ponto figures; Enable Banking's monthly minimum; Ponto's partner price.
- Ponto's NL bank list with business accounts.
- Hosting region, DPA and sub-processors of Ponto and Enable Banking.
- Enable Banking's end-user terms (page did not render) and its ownership.
- Salt Edge's EEA gateway partner.
- Business account coverage of TrueLayer, Yapily, finAPI, Plaid and Bizcuit's API offer.
- Whether PSD2 transaction ids match camt.053 references at each Dutch bank.
- Whether a vereniging's account, often with two signatories, can grant AIS consent online at each bank, or needs extra signing authority (Enable Banking says so for some Rabobank corporate accounts, 2.3).
- Rabobank, ABN AMRO and ING pages were read from search results only; rabobank.nl and developer.abnamro.com refused automated fetches.
- The DNB Q&A is from 2019; it was read through a fetch tool because dnb.nl refused curl. Whether DNB still holds it was not confirmed with DNB.
