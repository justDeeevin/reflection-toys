enum Thing {
    One(&'static str, u32),
    Two,
}

fn main() {
    reflection_toys::serde::serialize(
        &Thing::One("droddy", 19),
        &mut serde_json::Serializer::new(std::io::stdout()),
    )
    .unwrap();
}
