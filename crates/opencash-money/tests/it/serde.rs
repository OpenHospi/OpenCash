// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use opencash_money::Cents;

#[test]
fn cents_travel_as_a_json_integer() {
    let cents = Cents::new(-12_550).unwrap();
    assert_eq!(serde_json::to_string(&cents).unwrap(), "-12550");
    assert_eq!(serde_json::from_str::<Cents>("-12550").unwrap(), cents);
    assert_eq!(
        serde_json::from_str::<Cents>(&i64::MAX.to_string()).unwrap(),
        Cents::MAX
    );
}

#[test]
fn reading_refuses_what_cents_cannot_hold() {
    assert!(
        serde_json::from_str::<Cents>(&i64::MIN.to_string()).is_err(),
        "i64::MIN has no negation"
    );
    assert!(serde_json::from_str::<Cents>("12.5").is_err(), "a float is never money");
    assert!(
        serde_json::from_str::<Cents>("\"125\"").is_err(),
        "a string is not an integer"
    );
}
