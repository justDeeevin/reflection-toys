use super::RawSerdeAny;
use crate::*;
use ::serde::ser::*;

pub fn serialize<T: 'static, S: Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    serialize_type(
        Type::of::<T>(),
        unsafe { std::slice::from_raw_parts(v as *const _ as *const u8, size_of::<T>()) },
        s,
    )
}

// TODO: newtype
pub fn serialize_type<S: Serializer>(ty: Type, bytes: &[u8], ser: S) -> Result<S::Ok, S::Error> {
    match ty {
        Type::Tuple(items) => {
            let mut tuple = ser.serialize_tuple(items.len())?;
            let mut offset = 0;
            for item in items {
                tuple.serialize_element(&RawSerdeAny::new(item, &mut offset, bytes))?;
            }
            tuple.end()
        }
        Type::Array(element, len) => {
            let mut tuple = ser.serialize_tuple(len)?;
            let size = element.size().unwrap();
            for i in 0..len {
                tuple.serialize_element(&RawSerdeAny::new(element, &mut (size * i), bytes))?;
            }
            tuple.end()
        }
        Type::Struct(s) => match s.fields {
            Fields::Named(fields) => {
                let mut ser = ser.serialize_struct(s.name, fields.len())?;
                let mut offset = 0;
                for (name, ty) in fields {
                    ser.serialize_field(name, &RawSerdeAny::new(ty, &mut offset, bytes))?;
                }
                ser.end()
            }
            Fields::Unnamed(fields) => {
                if fields.is_empty() {
                    ser.serialize_unit_struct(s.name)
                } else {
                    let mut ser = ser.serialize_tuple_struct(s.name, fields.len())?;
                    let mut offset = 0;
                    for field in fields {
                        ser.serialize_field(&RawSerdeAny::new(field, &mut offset, bytes))?;
                    }
                    ser.end()
                }
            }
        },
        Type::Enum { .. } => todo!("detect variant"),
        Type::Bool => ser.serialize_bool(bytes[0] != 0),
        Type::Char => ser.serialize_char(unsafe { read(bytes) }),
        Type::Int { signed, width } => match width {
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
        Type::Float(width) => match width {
            FloatWidth::Single => ser.serialize_f32(unsafe { read(bytes) }),
            FloatWidth::Double => ser.serialize_f64(unsafe { read(bytes) }),
        },
        Type::Pointer(at) => match at {
            Type::Str => ser.serialize_str(unsafe { read(bytes) }),
            Type::Slice(ty) => {
                let slice = unsafe { read::<&[u8]>(bytes) };
                ser.collect_seq(
                    slice
                        .chunks_exact(ty.size().unwrap())
                        .map(|bytes| RawSerdeAny { bytes, ty }),
                )
            }
            ty => {
                let bytes = unsafe { std::slice::from_raw_parts(read(bytes), ty.size().unwrap()) };
                serialize_type(*ty, bytes, ser)
            }
        },
        Type::Slice(_) | Type::Str => panic!("unsized"),
    }
}

unsafe fn read<T: Copy>(bytes: &[u8]) -> T {
    unsafe { *(bytes.as_ptr() as *const _) }
}
