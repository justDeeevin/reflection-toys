use serde_json::ser::PrettyFormatter;
mod test;

fn main() {
    reflection_toys::serde::serialize(
        &test::Test::default(),
        &mut serde_json::Serializer::with_formatter(std::io::stdout(), PrettyFormatter::default()),
    )
    .unwrap();
}
