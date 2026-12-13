struct Foo {
    name: &'static str,
    age: u8,
}

fn main() {
    reflection_toys::serde::serialize(
        &Foo {
            name: "devin",
            age: 19,
        },
        &mut serde_json::Serializer::new(std::io::stdout()),
    )
    .unwrap();
}
