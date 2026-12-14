mod ser;
pub use ser::serialize;
mod de;
pub use de::{ErasedDeserialize, deserialize};

/// Wrapper to serialize or deserialize any type using reflection.
pub struct SerdeAny<T>(pub T);

impl<T: 'static> serde::Serialize for SerdeAny<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serialize(self, serializer)
    }
}

impl<'de, T: 'static> serde::Deserialize<'de> for SerdeAny<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserialize(deserializer)
    }
}
