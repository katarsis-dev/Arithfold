#[path = "../src/money.rs"]
mod money;
use money::*;
#[test]
fn exact_and_locale() {
    assert_eq!(minor("1.234,00", "EUR", ',').unwrap(), 123400);
    assert_eq!(minor("12,345", "JPY", '.').unwrap(), 12345);
    assert_eq!(
        minor("-92233720368547758.07", "USD", '.').unwrap(),
        -i64::MAX
    );
    for bad in [
        "1.005",
        "NaN",
        "1e5",
        "1,00",
        "9999999999999999999999",
        "1.",
        "-92233720368547758.08",
    ] {
        assert!(minor(bad, "USD", '.').is_err(), "{bad}");
    }
}
#[test]
fn gold03_04() {
    for sign in [-1, 1] {
        assert_eq!(
            movement("", "100", "", "USD", '.', sign).unwrap(),
            sign * 10000
        );
        assert_eq!(
            movement("", "", "100", "USD", '.', sign).unwrap(),
            -sign * 10000
        );
    }
    assert!(movement("", "12", "11", "USD", '.', 1).is_err());
}
#[test]
fn gold24_25() {
    assert_eq!(post(1005, 10).unwrap(), (100, -5));
    assert_eq!(post(1015, 10).unwrap(), (102, 5));
    assert_eq!(post(-1015, 10).unwrap(), (-102, -5));
    assert_eq!(balance(Some(50000), &[10000, -4000], Some(56000)), Some(0));
    assert_eq!(balance(None, &[], Some(0)), None);
}
