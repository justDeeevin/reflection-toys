use crate::*;
use ::serde::de::*;
use std::{
    collections::{HashMap, HashSet},
    mem::MaybeUninit,
};

mod visit;

trait ErasedDeserialize {
    fn erased_deserialize<'a>(
        self: *const Self,
        deserializer: &mut dyn erased_serde::Deserializer<'a>,
    ) -> Result<Vec<MaybeUninit<u8>>, erased_serde::Error>;
}

impl<T: DeserializeOwned> ErasedDeserialize for T {
    fn erased_deserialize<'a>(
        self: *const Self,
        deserializer: &mut dyn erased_serde::Deserializer<'a>,
    ) -> Result<Vec<MaybeUninit<u8>>, erased_serde::Error> {
        <Self as Deserialize>::deserialize(deserializer)
            .map(std::mem::ManuallyDrop::new)
            .map(move |v| {
                unsafe { std::slice::from_raw_parts((&raw const v) as *const _, size_of::<Self>()) }
                    .to_vec()
            })
    }
}

struct DeserializeAnyBytes<'a> {
    buf: &'a mut [MaybeUninit<u8>],
    ty: &'a Type<dyn ErasedDeserialize>,
}

impl<'a> DeserializeAnyBytes<'a> {
    fn new(field: &'a Field<dyn ErasedDeserialize>, buf: &'a mut [MaybeUninit<u8>]) -> Self {
        Self {
            buf: &mut buf[field.offset..field.offset + field.ty.size.unwrap()],
            ty: &field.ty,
        }
    }
}

impl<'de> DeserializeSeed<'de> for DeserializeAnyBytes<'_> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserialize_type(*self.ty, self.buf, deserializer)
    }
}

/// Deserialize any type using reflection.
///
/// # Limitations
///
/// Custom impl detection is limited to types implementing [`DeserializeOwned`], and serde's
/// provided impls on wrappers cannot be detected. This is due to a current limitation of
/// `try_as_dyn`, where impl blocks with certain kinds of lifetime bounds can't be used. See [this
/// section of the docs](std::any::try_as_dyn#lifetime-dependent-impls) for details.
pub fn deserialize<'de, T: 'static, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    let mut buf = vec![MaybeUninit::new(0); size_of::<T>()];
    deserialize_type(Type::of::<T>(), &mut buf, d)?;
    Ok(unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const _ as *const _) })
}

fn deserialize_type<'de, D: Deserializer<'de>>(
    ty: Type<dyn ErasedDeserialize>,
    buf: &mut [MaybeUninit<u8>],
    d: D,
) -> Result<(), D::Error> {
    if let Some(object) = ty.trait_object(std::ptr::null::<u8>()) {
        buf.copy_from_slice(
            &object
                .erased_deserialize(&mut <dyn erased_serde::Deserializer>::erase(d))
                .map_err(|e| e.as_serde_de_error())?,
        );
        return Ok(());
    }
    let visitor = ty.visitor(buf);

    match ty.info {
        TypeInfo::Tuple(items) => d.deserialize_tuple(items.len(), visitor)?,
        TypeInfo::Array(_, len) => d.deserialize_tuple(len, visitor)?,
        TypeInfo::Struct(s) => match s.fields {
            Fields::Unnamed([]) => d.deserialize_unit_struct(s.name, visitor)?,
            Fields::Unnamed([_]) => d.deserialize_newtype_struct(s.name, visitor)?,
            Fields::Unnamed(fields) => d.deserialize_tuple_struct(s.name, fields.len(), visitor)?,
            Fields::Named { names, .. } => d.deserialize_struct(s.name, names, visitor)?,
        },
        TypeInfo::Enum { .. } => todo!(),
        TypeInfo::Bool => d.deserialize_bool(visitor)?,
        TypeInfo::Char => d.deserialize_char(visitor)?,
        TypeInfo::Int { signed, width } => match width {
            IntWidth::Eight => {
                if signed {
                    d.deserialize_i8(visitor)?;
                } else {
                    d.deserialize_u8(visitor)?;
                }
            }
            IntWidth::Sixteen => {
                if signed {
                    d.deserialize_i16(visitor)?;
                } else {
                    d.deserialize_u16(visitor)?;
                }
            }
            IntWidth::ThirtyTwo => {
                if signed {
                    d.deserialize_i32(visitor)?;
                } else {
                    d.deserialize_u32(visitor)?;
                }
            }
            IntWidth::SixtyFour => {
                if signed {
                    d.deserialize_i64(visitor)?;
                } else {
                    d.deserialize_u64(visitor)?;
                }
            }
            IntWidth::OneTwentyEight => {
                if signed {
                    d.deserialize_i128(visitor)?;
                } else {
                    d.deserialize_u128(visitor)?;
                }
            }
        },
        TypeInfo::Float(width) => match width {
            FloatWidth::Single => d.deserialize_f32(visitor)?,
            FloatWidth::Double => d.deserialize_f64(visitor)?,
        },
        TypeInfo::Str | TypeInfo::Slice(_) => panic!("unsized"),
        TypeInfo::Pointer(_) => panic!("can't deserialize a pointer"),
        TypeInfo::Other => panic!("other"),
    }

    Ok(())
}
