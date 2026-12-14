use reflection_toys::{Type, serde::ErasedDeserialize};
use serde::de::{Visitor, value::Error};

type Int = i32;
type Uint = u32;

const INT_TYPE: Type<dyn ErasedDeserialize> = Type::of::<Int>();
const UINT_TYPE: Type<dyn ErasedDeserialize> = Type::of::<Uint>();

#[test]
fn visit_smaller_int() {
    let vec = INT_TYPE.info.visit_i16::<Error>(1).expect("visitor error");
    let bytes = vec.as_array().expect("bad vector length");
    assert_eq!(Int::from_ne_bytes(*bytes), 1);
}

#[test]
fn visit_unexpected_negative() {
    let res = UINT_TYPE.info.visit_i16::<Error>(-1);
    assert!(
        res.is_err(),
        "value was {}",
        Uint::from_ne_bytes(*res.unwrap().as_array().expect("bad vector length"))
    );
}

#[test]
fn visit_too_large_int() {
    let res = INT_TYPE.info.visit_i64::<Error>(Int::MAX as i64 + 1);
    assert!(
        res.is_err(),
        "value was {}",
        Int::from_ne_bytes(*res.unwrap().as_array().expect("bad vector length"))
    );
}

#[derive(Debug)]
#[allow(dead_code)]
struct Foo {
    a: u8,
    b: u8,
}

#[test]
fn unknown_field() {
    let res = reflection_toys::serde::deserialize::<Foo, _>(
        &mut serde_json::Deserializer::from_str(r#"{"c": 1}"#),
    );
    assert!(res.is_err(), "value was {:?}", res.unwrap());
}

#[test]
fn missing_field() {
    let res = reflection_toys::serde::deserialize::<Foo, _>(
        &mut serde_json::Deserializer::from_str(r#"{"a": 1}"#),
    );
    assert!(res.is_err(), "value was {:?}", res.unwrap());
}
