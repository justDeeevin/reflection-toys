use crate::*;
use ::serde::de::*;
use std::collections::{HashMap, HashSet};

pub trait ErasedDeserialize {
    fn erased_deserialize<'a>(
        &self,
        deserializer: &mut dyn erased_serde::Deserializer<'a>,
    ) -> Result<Vec<u8>, erased_serde::Error>;
}

impl<T: DeserializeOwned> ErasedDeserialize for T {
    fn erased_deserialize<'a>(
        &self,
        deserializer: &mut dyn erased_serde::Deserializer<'a>,
    ) -> Result<Vec<u8>, erased_serde::Error> {
        <Self as Deserialize>::deserialize(deserializer).map(move |v| {
            unsafe { std::slice::from_raw_parts((&raw const v) as *const _, size_of::<Self>()) }
                .to_vec()
        })
    }
}

struct DeserializeAnyBytes<'a> {
    buf: &'a mut [u8],
    ty: &'a Type<dyn ErasedDeserialize>,
}

impl<'a> DeserializeAnyBytes<'a> {
    fn new(field: &'a Field<dyn ErasedDeserialize>, buf: &'a mut [u8]) -> Self {
        Self {
            buf: &mut buf[field.offset..field.offset + field.ty.info.size().unwrap()],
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
pub fn deserialize<'de, T: 'static, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    let mut buf = vec![0; size_of::<T>()];
    deserialize_type(Type::of::<T>(), &mut buf, d)?;
    Ok(unsafe { std::ptr::read(Box::into_raw(buf.into_boxed_slice()) as *const _) })
}

fn deserialize_type<'de, D: Deserializer<'de>>(
    ty: Type<dyn ErasedDeserialize>,
    buf: &mut [u8],
    d: D,
) -> Result<(), D::Error> {
    if let Some(object) = ty.trait_object(std::ptr::null::<u8>()) {
        buf.swap_with_slice(
            &mut unsafe { &*object }
                .erased_deserialize(&mut <dyn erased_serde::Deserializer>::erase(d))
                .map_err(|e| e.as_serde_de_error())?,
        );
        return Ok(());
    }

    match ty.info {
        TypeInfo::Tuple(items) => {
            buf.swap_with_slice(&mut d.deserialize_tuple(items.len(), ty.info)?);
            Ok(())
        }
        TypeInfo::Array(_, len) => {
            buf.swap_with_slice(&mut d.deserialize_tuple(len, ty.info)?);
            Ok(())
        }
        TypeInfo::Struct(s) => match s.fields {
            Fields::Unnamed([]) => {
                buf.swap_with_slice(&mut d.deserialize_unit_struct(s.name, ty.info)?);
                Ok(())
            }
            Fields::Unnamed([_]) => {
                buf.swap_with_slice(&mut d.deserialize_newtype_struct(s.name, ty.info)?);
                Ok(())
            }
            Fields::Unnamed(fields) => {
                buf.swap_with_slice(&mut d.deserialize_tuple_struct(
                    s.name,
                    fields.len(),
                    ty.info,
                )?);
                Ok(())
            }
            Fields::Named(_) => {
                buf.swap_with_slice(&mut d.deserialize_struct(
                    s.name,
                    s.fields.names(),
                    ty.info,
                )?);
                Ok(())
            }
        },
        _ => todo!(),
    }
}

macro_rules! visit_int {
    ($($fn:ident<$int:ty>)*) => {
        $(fn $fn<E: Error>(self, v: $int) -> Result<Self::Value, E> {
            match self {
                Self::Int { signed, width } => {
                    if v == 0 {
                        Ok(vec![0; self.size().unwrap()])
                    } else if (!signed && v < 0)
                        || ((width as usize) < size_of::<$int>() // filling a smaller int
                            && (
                                (signed && (v < -(1 << (width as $int - 1) /*signed min*/) || v >= 1 << (width as $int - 1) /*signed max*/))
                                || (!signed && v >= 1 << width as $int /*unsigned max (unsigned min is 0 which is checked for above*/)
                            ))
                    {
                        Err(Error::invalid_value(Unexpected::Signed(v as i64), &self))
                    } else {
                        let mut zeros = vec![0; self.size().unwrap() - size_of::<$int>()];
                        let bytes = v.to_ne_bytes();
                        Ok(if cfg!(target_endian = "little") {
                            let mut out = bytes.to_vec();
                            out.extend(zeros);
                            out
                        } else {
                            zeros.extend(bytes);
                            zeros
                        })
                    }
                }
                _ => Err(Error::invalid_type(Unexpected::Signed(v as i64), &self)),
            }
        })*
    }
}

macro_rules! visit_uint {
    ($($fn:ident<$int:ty>)*) => {
         $(fn $fn<E: Error>(self, v: $int) -> Result<Self::Value, E> {
             match self {
                 Self::Int { signed, width } => {
                     if v == 0 {
                         Ok(vec![0; self.size().unwrap()])
                     } else if width as usize <= size_of::<$int>()
                         && ((signed && v >= 1 << (width as $int - 1))
                             || (!signed && v >= 1 << width as $int))
                     {
                         Err(Error::invalid_value(Unexpected::Unsigned(v as u64), &self))
                     } else {
                         let mut zeros = vec![0; self.size().unwrap() - size_of::<$int>()];
                         let bytes = v.to_ne_bytes();
                         Ok(if cfg!(target_endian = "little") {
                             let mut out = bytes.to_vec();
                             out.extend(zeros);
                             out
                         } else {
                             zeros.extend(bytes);
                             zeros
                         })
                     }
                 }
                 _ => Err(Error::invalid_type(Unexpected::Unsigned(v as u64), &self)),
             }
         })*
    }
}

impl<'de> Visitor<'de> for TypeInfo<dyn ErasedDeserialize> {
    type Value = Vec<u8>;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(self.name())
    }

    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Bool => Ok(vec![v as u8]),
            _ => Err(Error::invalid_type(Unexpected::Bool(v), &self)),
        }
    }

    fn visit_i8<E>(self, v: i8) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Int { signed, .. } => {
                if v == 0 {
                    Ok(vec![0; self.size().unwrap()])
                } else if !signed && v < 0 {
                    Err(Error::invalid_value(Unexpected::Signed(v as i64), &self))
                } else {
                    let mut zeros = vec![0; self.size().unwrap() - 1];
                    Ok(if cfg!(target_endian = "little") {
                        let mut out = vec![v as u8];
                        out.extend(zeros);
                        out
                    } else {
                        zeros.push(v as u8);
                        zeros
                    })
                }
            }
            _ => Err(Error::invalid_type(Unexpected::Signed(v as i64), &self)),
        }
    }

    visit_int!(visit_i16<i16> visit_i32<i32> visit_i64<i64> visit_i128<i128>);

    fn visit_u8<E>(self, v: u8) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Int { signed, width } => {
                if v == 0 {
                    Ok(vec![0; self.size().unwrap()])
                } else if signed && width as u8 == 1 && v > i8::MAX as u8 {
                    Err(Error::invalid_value(Unexpected::Unsigned(v as u64), &self))
                } else {
                    let mut zeros = vec![0; self.size().unwrap() - 1];
                    Ok(if cfg!(target_endian = "little") {
                        let mut out = vec![v];
                        out.extend(zeros);
                        out
                    } else {
                        zeros.push(v);
                        zeros
                    })
                }
            }
            _ => Err(Error::invalid_type(Unexpected::Unsigned(v as u64), &self)),
        }
    }

    visit_uint!(visit_u16<u16> visit_u32<u32> visit_u64<u64> visit_u128<u128>);

    fn visit_f32<E>(self, v: f32) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Float(FloatWidth::Single) => Ok(v.to_ne_bytes().to_vec()),
            Self::Float(FloatWidth::Double) => Ok((v as f64).to_ne_bytes().to_vec()),
            _ => Err(Error::invalid_type(Unexpected::Float(v as f64), &self)),
        }
    }

    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Float(FloatWidth::Single) => {
                if v > f32::MAX as f64 || v < f32::MIN as f64 {
                    Err(Error::invalid_value(Unexpected::Float(v), &self))
                } else {
                    Ok((v as f32).to_ne_bytes().to_vec())
                }
            }
            Self::Float(FloatWidth::Double) => Ok(v.to_ne_bytes().to_vec()),
            _ => Err(Error::invalid_type(Unexpected::Float(v), &self)),
        }
    }

    fn visit_char<E>(self, v: char) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Char => Ok((v as u32).to_ne_bytes().to_vec()),
            _ => Err(Error::invalid_type(Unexpected::Char(v), &self)),
        }
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        todo!()
    }

    fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Array(
                Type {
                    info:
                        Self::Int {
                            signed: false,
                            width: IntWidth::Eight,
                        },
                    ..
                },
                len,
            ) => {
                if v.len() == len {
                    Ok(v.to_vec())
                } else {
                    Err(Error::invalid_length(v.len(), &self))
                }
            }
            _ => Err(Error::invalid_type(Unexpected::Bytes(v), &self)),
        }
    }

    fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        todo!()
    }

    fn visit_none<E>(self) -> Result<Self::Value, E>
    where
        E: Error,
    {
        todo!()
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self {
            Self::Tuple([]) => Ok(vec![]),
            _ => Err(Error::invalid_type(Unexpected::Unit, &self)),
        }
    }

    fn visit_newtype_struct<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        match self {
            Self::Struct(Struct {
                fields: Fields::Unnamed([field]),
                ..
            }) => {
                // TODO: is this safe? probably not :<
                let mut out = vec![0; self.size().unwrap()];
                deserialize_type(field.ty, &mut out[field.offset..], deserializer)?;
                Ok(out)
            }
            _ => Err(Error::invalid_type(Unexpected::NewtypeStruct, &self)),
        }
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        match self {
            Self::Tuple(items) => {
                let mut out = vec![0; self.size().unwrap()];
                for field in items {
                    seq.next_element_seed(DeserializeAnyBytes::new(field, &mut out))?;
                }
                Ok(out)
            }
            Self::Struct(s) => {
                let mut out = vec![0; self.size().unwrap()];
                for field in s.fields.unnamed() {
                    seq.next_element_seed(DeserializeAnyBytes::new(field, &mut out))?;
                }
                Ok(out)
            }
            Self::Array(element, len) => {
                let size = element.info.size().unwrap();
                let mut out = vec![0; size * len];
                for i in 0..len {
                    let offset = i * size;
                    seq.next_element_seed(DeserializeAnyBytes {
                        ty: element,
                        buf: &mut out[offset..offset + size],
                    })?;
                }
                Ok(out)
            }
            _ => Err(Error::invalid_type(Unexpected::Seq, &self)),
        }
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        match self {
            Self::Struct(Struct {
                fields: Fields::Named(fields),
                ..
            }) => {
                let mut out = vec![0; self.size().unwrap()];
                let indices = fields
                    .iter()
                    .enumerate()
                    .map(|(index, (name, _))| (*name, index))
                    .collect::<HashMap<_, _>>();
                let mut used_fields = HashSet::<&'static str>::default();

                while let Some(field) = map.next_key::<String>()? {
                    if let Some(field) = used_fields.get(field.as_str()) {
                        return Err(Error::duplicate_field(field));
                    }
                    let Some(index) = indices.get(field.as_str()) else {
                        return Err(Error::unknown_field(&field, Fields::Named(fields).names()));
                    };
                    used_fields.insert(fields[*index].0);
                    map.next_value_seed(DeserializeAnyBytes::new(&fields[*index].1, &mut out))?
                }

                if used_fields.len() == fields.len() {
                    Ok(out)
                } else {
                    Err(Error::missing_field(
                        fields
                            .iter()
                            .map(|(name, _)| *name)
                            .collect::<HashSet<_>>()
                            .difference(&used_fields)
                            .next()
                            .unwrap(),
                    ))
                }
            }
            _ => Err(Error::invalid_type(Unexpected::Map, &self)),
        }
    }

    fn visit_enum<A>(self, data: A) -> Result<Self::Value, A::Error>
    where
        A: EnumAccess<'de>,
    {
        todo!()
    }
}
