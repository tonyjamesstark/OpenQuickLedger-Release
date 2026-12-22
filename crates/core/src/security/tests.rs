use super::*;

#[test]
fn the_sample_key_opens_the_sample_book() {
    let b = crate::model::tests::sample();
    assert!(key_matches(&b, "k7qm 4trx 9w2h pz3n 6ydf 8bca"));
    assert!(!key_matches(&b, "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCB"));
}

#[test]
fn keys_group_and_normalize() {
    assert_eq!(group_key("k7qm4trx9"), "K7QM-4TRX-9");
    assert_eq!(norm_key("io-l0"), "1010");
    let k = new_key();
    assert_eq!(k.len(), 29);
    assert_eq!(group_key(&k), k);
}

#[test]
fn a_new_password_is_long_enough_and_typed_the_same_twice() {
    assert_eq!(new_pass_error("", ""), "Type a password in the first box.");
    assert!(new_pass_error("abc", "abc").starts_with("Use at least 6 characters."));
    assert!(new_pass_error("maple street", "maple stret").starts_with("The two boxes don’t match."));
    assert_eq!(new_pass_error("maple street", "maple street"), "");
}
