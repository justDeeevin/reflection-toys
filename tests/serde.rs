use types::Struct;

mod types;

#[test]
fn back_and_forth() {
    let data = Struct { a: 1, b: 2 };
    let json = serde_json::to_string(&reflection_toys::serde::SerdeAny(&data))
        .expect("serialization failed");
    let read: Struct =
        reflection_toys::serde::deserialize(&mut serde_json::Deserializer::from_str(&json))
            .expect("deserialization failed");
    assert_eq!(read, data);
}
