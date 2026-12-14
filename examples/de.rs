fn main() {
    let v: [u8; 3] = reflection_toys::serde::deserialize(
        &mut serde_json::Deserializer::from_reader(std::io::stdin()),
    )
    .unwrap();
    dbg!(v);
}
