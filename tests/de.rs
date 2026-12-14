mod types;
use types::Struct;

#[test]
fn unknown_field() {
    let res = reflection_toys::serde::deserialize::<Struct, _>(
        &mut serde_json::Deserializer::from_str(r#"{"c": 1}"#),
    );
    assert!(res.is_err(), "value was {:?}", res.unwrap());
}

#[test]
fn missing_field() {
    let res = reflection_toys::serde::deserialize::<Struct, _>(
        &mut serde_json::Deserializer::from_str(r#"{"a": 1}"#),
    );
    assert!(res.is_err(), "value was {:?}", res.unwrap());
}

#[test]
fn good_object() {
    let res: Struct = reflection_toys::serde::deserialize(&mut serde_json::Deserializer::from_str(
        r#"{"a": 1, "b": 2}"#,
    ))
    .expect("deserialization failed");

    assert_eq!(res, Struct { a: 1, b: 2 });
}
