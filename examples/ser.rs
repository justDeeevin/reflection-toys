use serde_json::ser::PrettyFormatter;

mod types;

fn main() {
    reflection_toys::serde::serialize(
        &types::Test::default(),
        &mut serde_json::Serializer::with_formatter(std::io::stdout(), PrettyFormatter::default()),
    )
    .unwrap();
}
