// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A trusted list of ETSI TS 119 612: the qualified services of a member state with the history
//! of their status, read for the CA/QC services that issue certificates for seals and the
//! qualified time-stamping services.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use der::{Decode, Encode};
use jiff::Timestamp;
use quick_xml::Reader;
use quick_xml::events::Event;
use x509_cert::Certificate;

use crate::path::{issued, valid_at};

const CA_QC: &str = "http://uri.etsi.org/TrstSvc/Svctype/CA/QC";
const QTST: &str = "http://uri.etsi.org/TrstSvc/Svctype/TSA/QTST";
const GRANTED: &str = "http://uri.etsi.org/TrstSvc/TrustedList/Svcstatus/granted";
const FOR_SEALS: &str = "http://uri.etsi.org/TrstSvc/TrustedList/SvcInfoExt/ForeSeals";
const FOR_PREFIX: &str = "http://uri.etsi.org/TrstSvc/TrustedList/SvcInfoExt/For";

/// Why a trusted list does not read.
#[derive(Debug, thiserror::Error)]
pub enum TrustedListError {
    /// The XML is not well-formed.
    #[error("the trusted list is no well-formed XML: {0}")]
    Xml(String),
    /// A service lacks its type, status or starting time, or a value does not read.
    #[error("a service of the trusted list is incomplete or unreadable")]
    Service,
}

/// The services of a trusted list that the verifier anchors on.
#[derive(Debug, Default)]
pub struct TrustedList {
    services: Vec<Service>,
}

#[derive(Debug, Default)]
struct Service {
    certificates: Vec<Certificate>,
    statuses: Vec<Status>,
}

/// One status of a service from its starting time on (TS 119 612 5.5.4 to 5.5.9 and 5.6).
#[derive(Debug, Default)]
struct Status {
    from: Option<Timestamp>,
    kind: String,
    status: String,
    /// The additional service information URIs, such as `ForeSeals`.
    uses: Vec<String>,
}

impl TrustedList {
    /// Reads the services of a trusted list.
    ///
    /// # Errors
    ///
    /// Returns a [`TrustedListError`] for XML that is not well-formed and a service that does not
    /// read.
    pub fn parse(xml: &str) -> Result<Self, TrustedListError> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);
        let mut list = Self::default();
        let mut stack: Vec<String> = Vec::new();
        let mut service: Option<Service> = None;
        let mut status: Option<Status> = None;
        loop {
            match reader
                .read_event()
                .map_err(|error| TrustedListError::Xml(error.to_string()))?
            {
                Event::Start(start) => {
                    let name = start.local_name().as_ref().to_owned();
                    match name.as_str() {
                        "TSPService" => service = Some(Service::default()),
                        "ServiceInformation" | "ServiceHistoryInstance" if service.is_some() => {
                            status = Some(Status::default());
                        }
                        _ => {}
                    }
                    stack.push(name);
                }
                Event::End(_) => match stack.pop().as_deref() {
                    Some("TSPService") => list.services.extend(service.take()),
                    Some("ServiceInformation" | "ServiceHistoryInstance") => {
                        if let (Some(service), Some(done)) = (service.as_mut(), status.take()) {
                            if done.from.is_none() || done.kind.is_empty() || done.status.is_empty() {
                                return Err(TrustedListError::Service);
                            }
                            service.statuses.push(done);
                        }
                    }
                    _ => {}
                },
                Event::Text(text) => {
                    let text = text.xml10_content();
                    let (Some(service), Some(status)) = (service.as_mut(), status.as_mut()) else {
                        continue;
                    };
                    let mut names = stack.iter().rev().map(String::as_str);
                    match (names.next(), names.next()) {
                        (Some("ServiceTypeIdentifier"), Some("ServiceInformation" | "ServiceHistoryInstance")) => {
                            status.kind = text.trim().to_owned();
                        }
                        (Some("ServiceStatus"), Some("ServiceInformation" | "ServiceHistoryInstance")) => {
                            status.status = text.trim().to_owned();
                        }
                        (Some("StatusStartingTime"), Some("ServiceInformation" | "ServiceHistoryInstance")) => {
                            status.from = Some(text.trim().parse().map_err(|_| TrustedListError::Service)?);
                        }
                        (Some("URI"), Some("AdditionalServiceInformation")) => status.uses.push(text.trim().to_owned()),
                        (Some("X509Certificate"), Some("DigitalId"))
                            if !stack.iter().any(|n| n == "ServiceHistory") =>
                        {
                            let base64: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                            let der = STANDARD.decode(base64).map_err(|_| TrustedListError::Service)?;
                            service
                                .certificates
                                .push(Certificate::from_der(&der).map_err(|_| TrustedListError::Service)?);
                        }
                        _ => {}
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }

        Ok(list)
    }

    /// Returns the certificate of a CA/QC service, granted for seals at `at`, that issued
    /// `certificate`.
    // NOTE: ETSI TS 119 612 V2.4.1 5.5.9.4: a CA/QC service whose additional service information
    // names no use issues for every use.
    pub(crate) fn seal_issuer(&self, certificate: &Certificate, at: Timestamp) -> Option<Certificate> {
        self.granted(CA_QC, at)
            .filter(|(_, status)| {
                let uses: Vec<&String> = status.uses.iter().filter(|uri| uri.starts_with(FOR_PREFIX)).collect();
                uses.is_empty() || uses.iter().any(|uri| *uri == FOR_SEALS)
            })
            .flat_map(|(service, _)| service.certificates.iter())
            .find(|issuer| valid_at(issuer, at) && issued(certificate, issuer))
            .cloned()
    }

    /// Tells whether a qualified time-stamping service granted at `at` or `now` vouches for the
    /// time-stamping unit `unit`: `Some(None)` when the service names `unit` itself,
    /// `Some(Some(issuer))` when the service's certificate issued it.
    // NOTE: the Dutch trusted list (sequence 81) lists DigiCert's time-stamping CAs only from
    // 2026-11-26, when they moved from QuoVadis, with no history; the status at `now` covers the
    // stamps they made before that day.
    pub(crate) fn timestamp_issuer(
        &self,
        unit: &Certificate,
        at: Timestamp,
        now: Timestamp,
    ) -> Option<Option<Certificate>> {
        let unit_der = unit.to_der().ok()?;
        let certificates: Vec<&Certificate> = self
            .granted(QTST, at)
            .chain(self.granted(QTST, now))
            .flat_map(|(service, _)| service.certificates.iter())
            .collect();
        if certificates
            .iter()
            .any(|certificate| certificate.to_der().is_ok_and(|der| der == unit_der))
        {
            return Some(None);
        }
        certificates
            .into_iter()
            .find(|issuer| valid_at(issuer, at) && issued(unit, issuer))
            .map(|issuer| Some(issuer.clone()))
    }

    /// Returns the services of type `kind` whose status at `at` is granted, with that status.
    fn granted<'s>(&'s self, kind: &'s str, at: Timestamp) -> impl Iterator<Item = (&'s Service, &'s Status)> {
        self.services.iter().filter_map(move |service| {
            let status = service
                .statuses
                .iter()
                .filter(|status| status.from.is_some_and(|from| from <= at))
                .max_by_key(|status| status.from)?;
            (status.kind == kind && status.status == GRANTED).then_some((service, status))
        })
    }
}
