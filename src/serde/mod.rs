mod ser;
pub use ser::serialize;
mod de;
pub use de::deserialize;

/// Wrapper to serialize or deserialize any type using reflection.
pub struct SerdeAny<'a, T>(pub &'a T);

impl<'a, T: 'static> serde::Serialize for SerdeAny<'a, T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serialize(self.0, serializer)
    }
}

impl<'a, 'de, T: 'static> serde::Deserialize<'de> for SerdeAny<'a, T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserialize(deserializer)
    }
}
