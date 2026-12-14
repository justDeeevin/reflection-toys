fn main() {
    reflection_toys::serde::serialize(
        &String::from("droddyrox"),
        &mut serde_json::Serializer::new(std::io::stdout()),
    )
    .unwrap();
}
