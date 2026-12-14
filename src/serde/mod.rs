use crate::{Field, Type};

mod ser;
pub use ser::serialize;

/// Wrapper to serialize any type using reflection.
pub struct SerdeAny<T>(pub T);

impl<T: 'static> serde::Serialize for SerdeAny<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serialize(self, serializer)
    }
}

struct RawSerdeAny<'a, Dyn: ?Sized + 'static> {
    bytes: &'a [u8],
    ty: &'a Type<Dyn>,
}

impl<'a, Dyn: ?Sized> RawSerdeAny<'a, Dyn> {
    fn new(field: &'a Field<Dyn>, parent: &'a [u8]) -> Self {
        Self {
            bytes: &parent[field.offset..field.offset + field.ty.info.size().unwrap()],
            ty: &field.ty,
        }
    }
}

impl serde::Serialize for RawSerdeAny<'_, dyn erased_serde::Serialize> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        ser::serialize_type(*self.ty, self.bytes, serializer)
    }
}
