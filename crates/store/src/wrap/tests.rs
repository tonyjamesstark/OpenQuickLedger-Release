use super::*;

#[test]
fn only_the_same_secret_unwraps() {
    let k: Key = random();
    let w = wrap("blue door on maple street", &k);
    assert_eq!(unwrap("blue door on maple street", &w), Some(k));
    assert_eq!(unwrap("blue door on maple stree", &w), None);
    let mut bad = w.clone();
    bad.sealed.replace_range(0..2, if &bad.sealed[0..2] == "00" { "01" } else { "00" });
    assert_eq!(unwrap("blue door on maple street", &bad), None);
    assert_eq!(unwrap("x", &Wrap { m: u32::MAX, ..w.clone() }), None);
    assert_eq!(unwrap("x", &Wrap { nonce: "zz".into(), ..w }), None);
}
