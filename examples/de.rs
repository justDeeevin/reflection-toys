mod types;

const JSON: &str = include_str!("owned_test.json");

fn main() {
    let v: types::OwnedTest =
        reflection_toys::serde::deserialize(&mut serde_json::Deserializer::from_str(JSON)).unwrap();
    dbg!(reflection_toys::debug::DebugAny(v));
}
