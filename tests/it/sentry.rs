// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::testing::prelude::*;

/// A failure whose message carries everything that must stay out of Sentry. The IBAN is synthetic:
/// its check digits are valid and no bank has the code TEST.
#[derive(Debug, thiserror::Error)]
#[error("booking of € 1.234,56 for Jan Jansen <jan@example.test> to NL05TEST0417164300 failed: {body}")]
struct LeakyFailure {
    body: String,
}

#[laravel::test]
async fn a_failure_reaches_sentry_without_ledger_or_personal_data(_app: Application) {
    let events = sentry::test::with_captured_events(|| {
        laravel::report(LeakyFailure {
            body: r#"{"naam":"Jan Jansen","bedrag":123456}"#.to_owned(),
        });
    });

    assert_eq!(events.len(), 1);
    let exception = &events[0].exception[0];
    assert!(exception.ty.ends_with("LeakyFailure"), "{}", exception.ty);
    assert!(
        exception
            .stacktrace
            .as_ref()
            .is_some_and(|trace| !trace.frames.is_empty())
    );
    let sent = serde_json::to_string(&events[0]).expect("an event serialises");
    for kept_out in [
        "1.234,56",
        "Jan Jansen",
        "jan@example.test",
        "NL05TEST0417164300",
        "naam",
        "bedrag",
    ] {
        assert!(!sent.contains(kept_out), "the event holds {kept_out}: {sent}");
    }
}

#[laravel::test]
async fn an_expected_outcome_does_not_reach_sentry(_app: Application) {
    let events = sentry::test::with_captured_events(|| laravel::report(laravel::abort(404)));

    assert!(events.is_empty());
}
