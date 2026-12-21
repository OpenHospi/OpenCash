// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use super::*;

// NOTE: decision on #558 (2026-12-18): while pending only the invitation, the codes, security
// notices, the team's notice and the warnings before deletion go out.
#[test]
fn a_pending_vereniging_sends_only_the_allowed_kinds_of_mail() {
    let allowed = [
        MailKind::Invitation,
        MailKind::SignupCode,
        MailKind::RecoveryCode,
        MailKind::EmailConfirmation,
        MailKind::UnknownDevice,
        MailKind::FailedSecondFactor,
        MailKind::PasskeyChanged,
        MailKind::HardwareKeyRequired,
        MailKind::TeamSignupNotice,
        MailKind::TeamAnswerNotice,
        MailKind::DecisionNotice,
        MailKind::TeamKvkExtractNotice,
        MailKind::TeamTakeoverNotice,
        MailKind::TakeoverRequested,
        MailKind::TakeoverObjected,
        MailKind::AgreementConfirmed,
        MailKind::AdminNotice,
        MailKind::Dormancy,
        MailKind::RetentionNotice,
        MailKind::LeavingSet,
        MailKind::LeavingWithdrawn,
        MailKind::DeletionConfirmed,
    ];
    for kind in allowed {
        assert!(kind.held_for().is_none(), "{kind:?}");
    }
    let a = VerenigingId::from(1);
    for kind in [
        MailKind::DeclaratieSubmitted(a),
        MailKind::BoekjaarReopened(a),
        MailKind::PontoConsent(a),
        MailKind::McpSwitched(a),
        MailKind::VerenigingDetailsChanged(a),
    ] {
        assert!(!kind.held_for().is_none(), "{kind:?}");
    }
}
