use crate::Type;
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
    fn new(ty: &'a Type, offset: &mut usize, parent: &'a [u8]) -> Self {
        let size = ty.size().unwrap();
        let out = Self {
            bytes: &parent[*offset..*offset + size],
            ty,
        };
        *offset += size;
        out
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
