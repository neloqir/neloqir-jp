#![cfg(feature = "serde")]

use jp_corporate_number::{CorporateNumber, InvoiceNumber};

#[test]
fn serde_roundtrip() {
    let n: CorporateNumber = serde_json::from_str("\"8700110005901\"").unwrap();
    assert_eq!(serde_json::to_string(&n).unwrap(), "\"8700110005901\"");

    let inv: InvoiceNumber = serde_json::from_str("\"t8700-1100-05901\"").unwrap();
    assert_eq!(serde_json::to_string(&inv).unwrap(), "\"T8700110005901\"");

    assert!(serde_json::from_str::<CorporateNumber>("\"1700110005901\"").is_err());
    assert!(serde_json::from_str::<InvoiceNumber>("\"8700110005901\"").is_err());
}

#[test]
fn real_world_number() {
    // 国税庁自身の法人番号
    assert!(CorporateNumber::is_valid("7000012050002"));
}
