use crate::*;
use ::serde::{Serialize as _, ser::*};
use erased_serde::Serialize;

struct SerializeAnyBytes<'a> {
    bytes: &'a [u8],
    ty: &'a Type<dyn erased_serde::Serialize>,
}

impl<'a> SerializeAnyBytes<'a> {
    fn new(field: &'a Field<dyn erased_serde::Serialize>, parent: &'a [u8]) -> Self {
        Self {
            bytes: &parent[field.offset..field.offset + field.ty.size.unwrap()],
            ty: &field.ty,
        }
    }
}

impl ::serde::Serialize for SerializeAnyBytes<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ::serde::Serializer,
    {
        serialize_type(*self.ty, self.bytes, serializer)
    }
}
/// Serialize any type using reflection.
pub fn serialize<T: 'static, S: Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    serialize_type(
        Type::of::<T>(),
        unsafe { std::slice::from_raw_parts(v as *const _ as *const _, size_of::<T>()) },
        s,
    )
}

pub fn serialize_type<S: Serializer>(
    ty: Type<dyn Serialize>,
    bytes: &[u8],
    ser: S,
) -> Result<S::Ok, S::Error> {
    if let Some(object) = ty.trait_object(bytes.as_ptr()) {
        return unsafe { &*object }.serialize(ser);
    }
    match ty.info {
        TypeInfo::Tuple(items) => {
            if items.is_empty() {
                return ser.serialize_unit();
            }
            let mut tuple = ser.serialize_tuple(items.len())?;
            for item in items {
                tuple.serialize_element(&SerializeAnyBytes::new(item, bytes))?;
            }
            tuple.end()
        }
        TypeInfo::Array(element, len) => {
            let mut tuple = ser.serialize_tuple(len)?;
            let size = element.size.unwrap();
            for i in 0..len {
                tuple.serialize_element(&SerializeAnyBytes::new(
                    &Field {
                        ty: *element,
                        offset: size * i,
                    },
                    bytes,
                ))?;
            }
            tuple.end()
        }
        TypeInfo::Struct(s) => match s.fields {
            Fields::Named { fields, names } => {
                let mut ser = ser.serialize_struct(s.name, fields.len())?;
                for (name, field) in names.iter().zip(fields) {
                    ser.serialize_field(name, &SerializeAnyBytes::new(field, bytes))?;
                }
                ser.end()
            }
            Fields::Unnamed([]) => ser.serialize_unit_struct(s.name),
            Fields::Unnamed([field]) => {
                ser.serialize_newtype_struct(s.name, &SerializeAnyBytes::new(field, bytes))
            }
            Fields::Unnamed(fields) => {
                let mut ser = ser.serialize_tuple_struct(s.name, fields.len())?;
                for field in fields {
                    ser.serialize_field(&SerializeAnyBytes::new(field, bytes))?;
                }
                ser.end()
            }
        },
        TypeInfo::Enum {
            name,
            variants,
            getter,
            ..
        } => {
            let variant = unsafe { getter(bytes.as_ptr() as *const _) };
            // type annotation for rust-analyzer
            let (s, index): (&Struct<dyn Serialize>, usize) = variants
                .iter()
                .enumerate()
                .find_map(|(index, (id, s))| {
                    if *id == variant {
                        Some((s, index))
                    } else {
                        None
                    }
                })
                .unwrap();

            match s.fields {
                Fields::Named { fields, names } => {
                    let mut ser =
                        ser.serialize_struct_variant(name, index as u32, s.name, fields.len())?;
                    for (name, field) in names.iter().zip(fields) {
                        ser.serialize_field(name, &SerializeAnyBytes::new(field, bytes))?;
                    }
                    ser.end()
                }
                Fields::Unnamed([]) => ser.serialize_unit_variant(name, index as u32, s.name),
                Fields::Unnamed([field]) => ser.serialize_newtype_variant(
                    name,
                    index as u32,
                    s.name,
                    &SerializeAnyBytes::new(field, bytes),
                ),
                Fields::Unnamed(fields) => {
                    let mut ser =
                        ser.serialize_tuple_variant(name, index as u32, s.name, fields.len())?;
                    for field in fields {
                        ser.serialize_field(&SerializeAnyBytes::new(field, bytes))?;
                    }
                    ser.end()
                }
            }
        }
        TypeInfo::Bool => ser.serialize_bool(bytes[0] != 0),
        TypeInfo::Char => ser.serialize_char(unsafe { read(bytes) }),
        TypeInfo::Int { signed, width } => match width {
            IntWidth::Eight => {
                if signed {
                    ser.serialize_i8(bytes[0] as i8)
                } else {
                    ser.serialize_u8(bytes[0])
                }
            }
            IntWidth::Sixteen => {
                if signed {
                    ser.serialize_i16(unsafe { read(bytes) })
                } else {
                    ser.serialize_u16(unsafe { read(bytes) })
                }
            }
            IntWidth::ThirtyTwo => {
                if signed {
                    ser.serialize_i32(unsafe { read(bytes) })
                } else {
                    ser.serialize_u32(unsafe { read(bytes) })
                }
            }
            IntWidth::SixtyFour => {
                if signed {
                    ser.serialize_i64(unsafe { read(bytes) })
                } else {
                    ser.serialize_u64(unsafe { read(bytes) })
                }
            }
            IntWidth::OneTwentyEight => {
                if signed {
                    ser.serialize_i128(unsafe { read(bytes) })
                } else {
                    ser.serialize_u128(unsafe { read(bytes) })
                }
            }
        },
        TypeInfo::Float(width) => match width {
            FloatWidth::Single => ser.serialize_f32(unsafe { read(bytes) }),
            FloatWidth::Double => ser.serialize_f64(unsafe { read(bytes) }),
        },
        TypeInfo::Pointer(at) => match at.info {
            TypeInfo::Str => ser.serialize_str(unsafe { read(bytes) }),
            TypeInfo::Slice(ty) => {
                let slice = unsafe { read::<*const [()]>(bytes) };
                ser.collect_seq(
                    unsafe {
                        std::slice::from_raw_parts(
                            slice as *const _,
                            ty.size.unwrap() * std::ptr::metadata(slice),
                        )
                    }
                    .chunks_exact(ty.size.unwrap())
                    .map(|bytes| SerializeAnyBytes { bytes, ty }),
                )
            }
            _ => serialize_type(
                *at,
                unsafe { std::slice::from_raw_parts(read(bytes), at.size.unwrap()) },
                ser,
            ),
        },
        TypeInfo::Slice(_) | TypeInfo::Str => panic!("unsized"),
        TypeInfo::Other => panic!("TypeInfo::Other"),
    }
}
