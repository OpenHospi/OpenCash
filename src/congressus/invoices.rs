// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The sale invoices of a Congressus administration, read one page at a time.

use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::money::Euros;
use super::{Congressus, CongressusError};

/// The most invoices Congressus returns on one page.
// NOTE: Congressus API v30, "Pagination": `page_size` is at most 100.
const PAGE_SIZE: u32 = 100;

/// The statuses OpenCash reads; a `concept` invoice is not issued yet (decided on #58).
// NOTE: Congressus API v30 OpenAPI, `GET /v30/sale-invoices` parameter `invoice_status`.
const READ: [&str; 6] = ["open", "pending_payment", "late", "reminded", "paid", "uncollectible"];

/// The status of a sale invoice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    Open,
    PendingPayment,
    Late,
    Reminded,
    Paid,
    Uncollectible,
}

impl InvoiceStatus {
    /// Returns the name Congressus gives the status.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::PendingPayment => "pending_payment",
            Self::Late => "late",
            Self::Reminded => "reminded",
            Self::Paid => "paid",
            Self::Uncollectible => "uncollectible",
        }
    }
}

/// What a sale invoice is for.
// NOTE: Congressus API v30 OpenAPI, `SaleInvoice.invoice_type`, which may be null.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceType {
    EventParticipation,
    Webshop,
    Contribution,
    Planning,
    Rental,
    Donation,
}

/// One page of sale invoices, each kept as its own JSON so one unreadable invoice does not refuse
/// the others.
#[derive(Debug, Deserialize)]
pub struct Page {
    pub data: Vec<Box<RawValue>>,
    pub has_next: bool,
    pub next_num: Option<u32>,
}

/// A sale invoice as Congressus sends it, with each amount read exactly.
#[derive(Debug)]
pub struct SaleInvoice {
    pub id: i64,
    /// When Congressus last changed the invoice, as it states it.
    pub modified: Option<String>,
    pub invoice_date: Option<Date>,
    pub status: InvoiceStatus,
    pub details: Details,
    pub price_inclusive_vat: Euros,
    pub price_exclusive_vat: Euros,
    pub vat: Euros,
    pub price_paid: Euros,
    pub price_unpaid: Euros,
}

/// The parts of an invoice OpenCash keeps encrypted: who it is for and what it holds.
#[derive(Debug, Serialize, Deserialize)]
pub struct Details {
    pub number: Option<String>,
    pub invoice_type: Option<InvoiceType>,
    pub member_id: Option<i64>,
    pub addressee: Option<String>,
    pub items: Vec<Item>,
    pub payments: Vec<Payment>,
    /// Whether Congressus collects the invoice by SEPA direct debit.
    #[serde(default)]
    pub use_direct_debit: bool,
}

impl Details {
    /// Returns what Congressus reports paid through Mollie, in ten-thousandths of a euro; `None`
    /// when the sum leaves the range.
    // NOTE: live read on the Congressus demo (#1120, 2026-12-20): a payment through Congressus'
    // Mollie checkout reads `payment_type` `external`, a payment marked by hand `bank / payment`.
    #[must_use]
    pub fn mollie_paid(&self) -> Option<i64> {
        self.payments
            .iter()
            .filter(|payment| {
                payment.payment_type.as_deref() == Some("external") && payment.payment_status.as_deref() == Some("paid")
            })
            .try_fold(0_i64, |sum, payment| {
                sum.checked_add(payment.payment_amount.ten_thousandths())
            })
    }
}

/// A line of an invoice.
#[derive(Debug, Serialize, Deserialize)]
pub struct Item {
    pub name: Option<String>,
    pub description: Option<String>,
    pub quantity: i64,
    pub price: Euros,
    pub vat_percentage: Euros,
}

/// A payment on an invoice, for what is paid (#58) and what of it came through Mollie (#1120).
#[derive(Debug, Serialize, Deserialize)]
pub struct Payment {
    pub id: i64,
    pub payment_date_time: Option<String>,
    pub payment_method: Option<String>,
    pub payment_type: Option<String>,
    pub payment_status: Option<String>,
    pub payment_amount: Euros,
}

/// Why OpenCash refused one invoice of a page.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("Congressus invoice {id:?}: {field}: {problem}")]
pub struct Refused {
    /// The invoice's Congressus id, when it has one.
    pub id: Option<i64>,
    /// The field that was refused.
    pub field: String,
    pub problem: String,
}

#[derive(Deserialize)]
struct Wire {
    id: i64,
    modified: Option<String>,
    invoice_date: Option<Date>,
    invoice_status: String,
    invoice_number: Option<String>,
    invoice_type: Option<InvoiceType>,
    member_id: Option<i64>,
    addressee: Option<String>,
    #[serde(default)]
    items: Vec<WireItem>,
    #[serde(default)]
    payments: Vec<WirePayment>,
    use_direct_debit: Option<bool>,
    currency: Option<String>,
    price_inclusive_vat: Box<RawValue>,
    price_exclusive_vat: Box<RawValue>,
    vat: Box<RawValue>,
    price_paid: Box<RawValue>,
    price_unpaid: Box<RawValue>,
}

#[derive(Deserialize)]
struct WireItem {
    name: Option<String>,
    description: Option<String>,
    quantity: i64,
    price: Box<RawValue>,
    vat_percentage: Option<Box<RawValue>>,
}

#[derive(Deserialize)]
struct WirePayment {
    id: i64,
    payment_date_time: Option<String>,
    payment_method: Option<String>,
    payment_type: Option<String>,
    payment_status: Option<String>,
    payment_amount: Box<RawValue>,
}

impl SaleInvoice {
    /// Reads one invoice of a page.
    ///
    /// # Errors
    ///
    /// Returns [`Refused`] naming the field: an amount that is no plain number or has more than
    /// four decimals, a currency other than EUR, an unknown status or a missing field.
    pub fn read(raw: &RawValue) -> Result<Option<Self>, Refused> {
        let wire: Wire = serde_json::from_str(raw.get()).map_err(|error| Refused {
            id: serde_json::from_str::<Id>(raw.get()).ok().map(|id| id.id),
            field: "invoice".to_owned(),
            problem: error.to_string(),
        })?;
        let id = wire.id;
        let refuse = |field: &str, problem: String| Refused {
            id: Some(id),
            field: field.to_owned(),
            problem,
        };
        let money =
            |field: &str, raw: &RawValue| Euros::parse(raw.get()).map_err(|error| refuse(field, error.to_string()));
        if wire.invoice_status == "concept" {
            return Ok(None);
        }
        let status = serde_json::from_value(serde_json::Value::String(wire.invoice_status))
            .map_err(|error| refuse("invoice_status", error.to_string()))?;
        // NOTE: docs/ARCHITECTURE.md 4.12 and reliability.md: OpenCash books euros only.
        if wire.currency.as_deref().is_some_and(|currency| currency != "EUR") {
            return Err(refuse("currency", "not EUR".to_owned()));
        }
        let vat = money("vat", &wire.vat)?;
        let items = wire
            .items
            .into_iter()
            .map(|item| {
                // NOTE: an item of a product without a VAT category has `vat_percentage` null (the
                // Congressus demo, #1015); it is an item without btw only on an invoice without btw.
                let vat_percentage = match &item.vat_percentage {
                    Some(raw) => money("items.vat_percentage", raw)?,
                    None if vat.ten_thousandths() == 0 => Euros::from_ten_thousandths(0),
                    None => {
                        return Err(refuse(
                            "items.vat_percentage",
                            "missing on an invoice with btw".to_owned(),
                        ));
                    }
                };
                Ok(Item {
                    name: item.name,
                    description: item.description,
                    quantity: item.quantity,
                    price: money("items.price", &item.price)?,
                    vat_percentage,
                })
            })
            .collect::<Result<_, Refused>>()?;
        let payments = wire
            .payments
            .into_iter()
            .map(|payment| {
                Ok(Payment {
                    id: payment.id,
                    payment_date_time: payment.payment_date_time,
                    payment_method: payment.payment_method,
                    payment_type: payment.payment_type,
                    payment_status: payment.payment_status,
                    payment_amount: money("payments.payment_amount", &payment.payment_amount)?,
                })
            })
            .collect::<Result<_, Refused>>()?;

        Ok(Some(Self {
            id,
            modified: wire.modified,
            invoice_date: wire.invoice_date,
            status,
            details: Details {
                number: wire.invoice_number,
                invoice_type: wire.invoice_type,
                member_id: wire.member_id,
                addressee: wire.addressee,
                items,
                payments,
                use_direct_debit: wire.use_direct_debit.unwrap_or_default(),
            },
            price_inclusive_vat: money("price_inclusive_vat", &wire.price_inclusive_vat)?,
            price_exclusive_vat: money("price_exclusive_vat", &wire.price_exclusive_vat)?,
            vat,
            price_paid: money("price_paid", &wire.price_paid)?,
            price_unpaid: money("price_unpaid", &wire.price_unpaid)?,
        }))
    }
}

#[derive(Deserialize)]
struct Id {
    id: i64,
}

impl Page {
    /// The day of the oldest `modified` on the page, read from its first ten characters so the
    /// zone Congressus writes it in does not matter; `None` for a page without one.
    #[must_use]
    pub fn oldest_modified(&self) -> Option<Date> {
        #[derive(Deserialize)]
        struct Modified {
            modified: Option<String>,
        }
        self.data
            .iter()
            .filter_map(|raw| serde_json::from_str::<Modified>(raw.get()).ok()?.modified)
            .filter_map(|modified| modified.get(..10)?.parse::<Date>().ok())
            .min()
    }
}

/// Which sale invoices a read asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Every invoice, in Congressus' own order: the weekly sweep.
    All,
    /// The most recently changed first, so a read stops once it reaches what it read before.
    ChangedFirst,
}

impl Congressus {
    /// Returns one page of the issued sale invoices dated from `from` to `to`, in `order`.
    ///
    /// # Errors
    ///
    /// Returns a [`CongressusError`] when Congressus refuses or does not answer, and
    /// [`CongressusError::Unreadable`] when the page itself is no page.
    pub async fn sale_invoices(&self, from: Date, to: Date, order: Order, page: u32) -> Result<Page, CongressusError> {
        // NOTE: Congressus API v30, "Filtering on period": an absolute period `YYYYMMDD..YYYYMMDD`.
        let period = format!("{}..{}", from.strftime("%Y%m%d"), to.strftime("%Y%m%d"));
        let mut query = vec![
            ("period_filter".to_owned(), period),
            ("page".to_owned(), page.to_string()),
            ("page_size".to_owned(), PAGE_SIZE.to_string()),
        ];
        query.extend(
            READ.iter()
                .map(|status| ("invoice_status".to_owned(), (*status).to_owned())),
        );
        // NOTE: Congressus API v30, `GET /v30/sale-invoices`, parameter `order`; the live check of
        // #1054 (2026-12-20) found every invoice with `modified` and `modified:desc` newest first.
        if order == Order::ChangedFirst {
            query.push(("order".to_owned(), "modified:desc".to_owned()));
        }
        let response = self.send(self.api().get("/sale-invoices").query(&query)).await?;

        serde_json::from_str(&response.text()).map_err(|_| CongressusError::Unreadable)
    }
}
