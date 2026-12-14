use crate::{Field, Type};
use serde::Serialize;

mod ser;
pub use ser::serialize;

pub struct SerdeAny<T>(pub T);

impl<T: 'static> Serialize for SerdeAny<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serialize(self, serializer)
    }
}

struct RawSerdeAny<'a> {
    bytes: &'a [u8],
    ty: &'a Type,
}

impl<'a> RawSerdeAny<'a> {
    fn new(field: &'a Field, parent: &'a [u8]) -> Self {
        Self {
            bytes: &parent[field.offset..field.offset + field.ty.size().unwrap()],
            ty: &field.ty,
        }
    }
}

impl Serialize for RawSerdeAny<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        ser::serialize_type(*self.ty, self.bytes, serializer)
    }
}
