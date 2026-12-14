use crate::*;
use std::fmt::{Debug, Formatter, Result};

/// Wrapper to debug format any type using reflection.
pub struct DebugAny<T>(pub T);

impl<T: 'static> Debug for DebugAny<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        debug(&self.0, f)
    }
}

struct RawDebugAny<'a> {
    bytes: &'a [u8],
    ty: &'a Type<dyn Debug>,
}

impl<'a> RawDebugAny<'a> {
    fn new(field: &'a Field<dyn Debug>, parent: &'a [u8]) -> Self {
        Self {
            bytes: &parent[field.offset..field.offset + field.ty.size.unwrap()],
            ty: &field.ty,
        }
    }
}

impl<'a> Debug for RawDebugAny<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        debug_type(*self.ty, self.bytes, f)
    }
}

/// Debug format any type using reflection.
pub fn debug<T: 'static>(v: &T, f: &mut Formatter<'_>) -> Result {
    debug_type(
        Type::of::<T>(),
        unsafe { std::slice::from_raw_parts(v as *const _ as *const _, size_of::<T>()) },
        f,
    )
}

fn debug_type(ty: Type<dyn Debug>, bytes: &[u8], f: &mut Formatter<'_>) -> Result {
    if let Some(vtable) = ty.trait_object(bytes.as_ptr()) {
        return unsafe { &*vtable }.fmt(f);
    }

    match ty.info {
        TypeInfo::Tuple(items) => {
            let mut tuple = f.debug_tuple("");
            for item in items {
                tuple.field(&RawDebugAny::new(item, bytes));
            }
            tuple.finish()
        }
        TypeInfo::Array(ty, _) => f
            .debug_list()
            .entries(
                bytes
                    .chunks_exact(ty.size.unwrap())
                    .map(|bytes| RawDebugAny { bytes, ty }),
            )
            .finish(),
        TypeInfo::Struct(s) => debug_struct(s, bytes, f),
        TypeInfo::Enum {
            variants, getter, ..
        } => {
            let variant = unsafe { getter(bytes.as_ptr() as *const _) };
            debug_struct(
                variants.iter().find(|(id, _)| *id == variant).unwrap().1,
                bytes,
                f,
            )
        }
        TypeInfo::Bool => unsafe { read::<bool>(bytes) }.fmt(f),
        TypeInfo::Char => unsafe { read::<char>(bytes) }.fmt(f),
        TypeInfo::Int { signed, width } => match width {
            IntWidth::Eight => {
                if signed {
                    unsafe { read::<i8>(bytes) }.fmt(f)
                } else {
                    unsafe { read::<u8>(bytes) }.fmt(f)
                }
            }
            IntWidth::Sixteen => {
                if signed {
                    unsafe { read::<i16>(bytes) }.fmt(f)
                } else {
                    unsafe { read::<u16>(bytes) }.fmt(f)
                }
            }
            IntWidth::ThirtyTwo => {
                if signed {
                    unsafe { read::<i32>(bytes) }.fmt(f)
                } else {
                    unsafe { read::<u32>(bytes) }.fmt(f)
                }
            }
            IntWidth::SixtyFour => {
                if signed {
                    unsafe { read::<i64>(bytes) }.fmt(f)
                } else {
                    unsafe { read::<u64>(bytes) }.fmt(f)
                }
            }
            IntWidth::OneTwentyEight => {
                if signed {
                    unsafe { read::<i128>(bytes) }.fmt(f)
                } else {
                    unsafe { read::<u128>(bytes) }.fmt(f)
                }
            }
        },
        TypeInfo::Float(width) => match width {
            FloatWidth::Single => unsafe { read::<f32>(bytes) }.fmt(f),
            FloatWidth::Double => unsafe { read::<f64>(bytes) }.fmt(f),
        },
        TypeInfo::Pointer(at) => match at.info {
            TypeInfo::Str => f.write_str(unsafe { read(bytes) }),
            TypeInfo::Slice(ty) => {
                let slice = unsafe { read::<*const [()]>(bytes) };
                f.debug_list()
                    .entries(
                        unsafe {
                            std::slice::from_raw_parts(
                                slice as *const _,
                                ty.size.unwrap() * std::ptr::metadata(slice),
                            )
                        }
                        .chunks_exact(ty.size.unwrap())
                        .map(|bytes| RawDebugAny { bytes, ty }),
                    )
                    .finish()
            }
            _ => debug_type(
                *at,
                unsafe { std::slice::from_raw_parts(read(bytes), at.size.unwrap()) },
                f,
            ),
        },
        TypeInfo::Slice(_) | TypeInfo::Str => panic!("unsized"),
        TypeInfo::Other => panic!("other"),
    }
}

fn debug_struct(s: Struct<dyn Debug>, bytes: &[u8], f: &mut Formatter<'_>) -> Result {
    match s.fields {
        Fields::Named { fields, names } => {
            let mut f = f.debug_struct(s.name);
            for (field, name) in fields.iter().zip(names) {
                f.field(name, &RawDebugAny::new(field, bytes));
            }
            f.finish()
        }
        Fields::Unnamed(fields) => {
            let mut f = f.debug_tuple(s.name);
            for field in fields {
                f.field(&RawDebugAny::new(field, bytes));
            }
            f.finish()
        }
    }
}
