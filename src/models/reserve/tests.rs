// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use super::{Flow, Via, mutatie};

// NOTE: RGS 3.9: the mutatie codes under the reserves and the result are level-5 children of
// their account's code.
#[test]
fn each_reserve_movement_takes_the_mutatie_code_rgs_has_for_it() {
    for (code, flow, via, expected) in [
        ("BEivBerBer", Flow::In, Via::Bestemming, Some("BEivBerBerAvh")),
        ("BEivBerBer", Flow::In, Via::Transfer, Some("BEivBerBerTad")),
        ("BEivBerBer", Flow::Out, Via::Bestemming, Some("BEivBerBerOad")),
        ("BEivBerBer", Flow::Out, Via::Transfer, Some("BEivBerBerOad")),
        ("BEivBefBef", Flow::In, Via::Bestemming, Some("BEivBefBefDot")),
        ("BEivBefBef", Flow::Out, Via::Transfer, Some("BEivBefBefOnt")),
        ("BEivOvrCor", Flow::In, Via::Bestemming, Some("BEivOvrCorToe")),
        ("BEivOvrCor", Flow::Out, Via::Bestemming, Some("BEivOvrCorOnt")),
        ("BEivOvrCor", Flow::In, Via::Transfer, Some("BEivOvrCorOve")),
        ("BEivOvrAlr", Flow::In, Via::Bestemming, Some("BEivOvrAlrAvh")),
        ("BEivOvrAlr", Flow::In, Via::Transfer, Some("BEivOvrAlrOve")),
        ("BEivOreRvh", Flow::Out, Via::Bestemming, Some("BEivOreRvhAll")),
        ("BEivBerBerTad", Flow::In, Via::Bestemming, None),
        ("BEivOvrOvr", Flow::In, Via::Transfer, None),
    ] {
        assert_eq!(mutatie(code, flow, via).as_deref(), expected, "{code}");
    }
}
