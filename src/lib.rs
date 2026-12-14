#![allow(internal_features)]
#![feature(
    const_heap,
    const_trait_impl,
    const_cmp,
    rustc_attrs,
    freeze,
    type_info,
    try_as_dyn,
    ptr_metadata
)]

use derive_where::derive_where;
use std::{
    any::{TryAsDynCompatible, TypeId},
    mem::type_info::{FieldId, TypeKind, VariantId},
    ptr::{DynMetadata, Pointee, Thin},
};

pub mod debug;
pub mod serde;

pub use debug::debug;

/// An empty trait
pub trait Empty {}

#[derive_where(Clone, Copy, Debug)]
/// Runtime type reflection.
///
/// The type parameter should be a trait object (e.g. `Type<dyn Debug>`).
pub struct Type<Dyn: ?Sized + 'static = dyn Empty> {
    pub info: TypeInfo<Dyn>,
    /// If the type implements the trait represented by `Dyn`, this will contain its vtable.
    pub vtable: Option<DynMetadata<Dyn>>,
}

#[allow(unpredictable_function_pointer_comparisons)]
#[derive_where(Clone, Copy, Debug)]
pub enum TypeInfo<Dyn: ?Sized + 'static = dyn Empty> {
    Tuple(&'static [Field<Dyn>]),
    Array(&'static Type<Dyn>, usize),
    Slice(&'static Type<Dyn>),
    Struct(Struct<Dyn>),
    Enum {
        name: &'static str,
        /// Contains `VariantId`s so you can get the reflection info of an instance of the enum with
        /// a linear search.
        variants: &'static [(VariantId, Struct<Dyn>)],
        /// See [`TypeId::variant_getter`].
        getter: unsafe fn(*const ()) -> VariantId,
    },
    Bool,
    Char,
    Int {
        signed: bool,
        width: IntWidth,
    },
    Float(FloatWidth),
    Str,
    Pointer(&'static Type<Dyn>),
    Other,
}

#[derive_where(Clone, Copy, Debug)]
/// A named heterogeneous sequence of types.
///
/// Either a struct or an enum variant.
pub struct Struct<Dyn: ?Sized + 'static = dyn Empty> {
    pub name: &'static str,
    pub fields: Fields<Dyn>,
}

#[rustc_comptime]
fn make_global<T: std::marker::Freeze>(v: T) -> &'static T {
    &vec![v].const_make_global()[0]
}

#[rustc_comptime]
fn type_of_id<'a, Dyn: TryAsDynCompatible<'a> + ?Sized>(id: TypeId) -> Type<Dyn> {
    let vtable = if let Some(t) = id.trait_info_of::<Dyn>() {
        Some(t.get_vtable())
    } else {
        None
    };
    let info = match id.info() {
        TypeKind::Tuple => TypeInfo::Tuple(unnamed_fields(id, 0)),
        TypeKind::Array => TypeInfo::Array(
            make_global(type_of_id(id.element_ty().unwrap())),
            id.array_len(),
        ),
        TypeKind::Slice => TypeInfo::Slice(make_global(type_of_id(id.element_ty().unwrap()))),
        TypeKind::Struct => TypeInfo::Struct(fields(id, 0)),
        TypeKind::Enum => {
            let mut variants = Vec::with_capacity(id.variants());
            let mut index = 0;
            while index < id.variants() {
                variants.push((id.variant(index), fields(id, index)));
                index += 1;
            }
            TypeInfo::Enum {
                name: id.name(),
                variants: variants.const_make_global(),
                getter: id.variant_getter(),
            }
        }
        TypeKind::Bool => TypeInfo::Bool,
        TypeKind::Char => TypeInfo::Char,
        TypeKind::Int => TypeInfo::Int {
            signed: id.is_signed(),
            width: match id.size() {
                Some(1) => IntWidth::Eight,
                Some(2) => IntWidth::Sixteen,
                Some(4) => IntWidth::ThirtyTwo,
                Some(8) => IntWidth::SixtyFour,
                Some(16) => IntWidth::OneTwentyEight,
                _ => panic!("bad int size"),
            },
        },
        TypeKind::Float => TypeInfo::Float(match id.size() {
            Some(2) => panic!("f16 is unsupported"),
            Some(4) => FloatWidth::Single,
            Some(8) => FloatWidth::Double,
            Some(16) => panic!("f128 is unsupported"),
            _ => panic!("bad float size"),
        }),
        TypeKind::Str => TypeInfo::Str,
        TypeKind::Reference | TypeKind::Pointer => {
            TypeInfo::Pointer(make_global(type_of_id(id.points_to().unwrap())))
        }
        TypeKind::DynTrait => panic!("unsupported type: trait object"),
        TypeKind::Union => panic!("unsupported type: union"),
        TypeKind::FnPtr => panic!("unsupported type: function pointer"),
        TypeKind::Never => panic!("unsupported type: never"),
        TypeKind::Other => TypeInfo::Other,
        _ => panic!("unsupported type: other"),
    };
    Type { vtable, info }
}

#[rustc_comptime]
fn unnamed_fields<'a, Dyn: TryAsDynCompatible<'a> + ?Sized>(
    id: TypeId,
    variant: usize,
) -> &'static [Field<Dyn>] {
    let mut fields = Vec::with_capacity(id.fields(variant));
    let mut index = 0;
    while index < id.fields(0) {
        fields.push(mkfield::<Dyn>(id.field(variant, index)));
        index += 1;
    }
    fields.const_make_global()
}

#[rustc_comptime]
fn named_fields<'a, Dyn: TryAsDynCompatible<'a> + ?Sized>(
    id: TypeId,
    variant: usize,
) -> &'static [(&'static str, Field<Dyn>)] {
    let mut fields = Vec::with_capacity(id.fields(variant));
    let mut index = 0;
    while index < id.fields(0) {
        let field = id.field(variant, index);
        fields.push((field.name(), mkfield::<Dyn>(field)));
        index += 1;
    }
    fields.const_make_global()
}

#[rustc_comptime]
fn fields<'a, Dyn: TryAsDynCompatible<'a> + ?Sized>(id: TypeId, variant: usize) -> Struct<Dyn> {
    let fields = if id.fields(variant) == 0 {
        Fields::Unnamed(&[])
    } else if id.field(variant, 0).name() == "0" {
        Fields::Unnamed(unnamed_fields::<Dyn>(id, variant))
    } else {
        Fields::Named(named_fields(id, variant))
    };
    Struct {
        name: id.name(),
        fields,
    }
}

impl<Dyn: ?Sized> TypeInfo<Dyn> {
    pub const fn name(self) -> &'static str {
        match self {
            TypeInfo::Tuple(&[]) => "unit",
            TypeInfo::Tuple(_) => "tuple",
            TypeInfo::Array { .. } | TypeInfo::Slice(_) => "list",
            TypeInfo::Struct(s) => s.name,
            TypeInfo::Enum { name, .. } => name,
            TypeInfo::Bool => "bool",
            TypeInfo::Char => "char",
            TypeInfo::Int { signed, width } => match width {
                IntWidth::Eight => {
                    if signed {
                        "i8"
                    } else {
                        "u8"
                    }
                }
                IntWidth::Sixteen => {
                    if signed {
                        "i16"
                    } else {
                        "u16"
                    }
                }
                IntWidth::ThirtyTwo => {
                    if signed {
                        "i32"
                    } else {
                        "u32"
                    }
                }
                IntWidth::SixtyFour => {
                    if signed {
                        "i64"
                    } else {
                        "u64"
                    }
                }
                IntWidth::OneTwentyEight => {
                    if signed {
                        "i128"
                    } else {
                        "u128"
                    }
                }
            },
            TypeInfo::Float(width) => match width {
                FloatWidth::Single => "f32",
                FloatWidth::Double => "f64",
            },
            TypeInfo::Str => "string",
            TypeInfo::Pointer(at) => at.info.name(),
            TypeInfo::Other => panic!("other"),
        }
    }
    pub const fn size(self) -> Option<usize> {
        match self {
            Self::Tuple(items) => {
                let mut out = 0;
                let mut i = 0;
                while i < items.len() {
                    out += items[i].ty.info.size().unwrap();
                    i += 1;
                }
                Some(out)
            }
            Self::Array(element, len) => Some(len * element.info.size().unwrap()),
            Self::Struct(s) => {
                let fields = s.fields.unnamed();
                let mut out = 0;
                let mut i = 0;
                while i < fields.len() {
                    out += fields[i].ty.info.size().unwrap();
                    i += 1;
                }
                Some(out)
            }
            Self::Enum { variants, .. } => {
                let mut out = 0;
                let mut i = 0;
                while i < variants.len() {
                    let size = Self::Struct(variants[i].1).size().unwrap();
                    if size > out {
                        out = size;
                    }
                    i += 1;
                }
                Some(out)
            }
            Self::Bool => Some(size_of::<bool>()),
            Self::Char => Some(size_of::<char>()),
            Self::Int { width, .. } => Some(width as usize),
            Self::Float(width) => Some(width as usize),
            Self::Pointer(at) => Some(size_of::<usize>() * (1 + at.info.size().is_none() as usize)),
            Self::Slice(_) | Self::Str | Self::Other => None,
        }
    }
}

impl<Dyn: ?Sized> Type<Dyn> {
    pub const fn of<'a, T: 'static>() -> Self
    where
        Dyn: TryAsDynCompatible<'a>,
    {
        const { type_of_id::<Dyn>(TypeId::of::<T>()) }
    }

    pub fn trait_object(&self, ptr: *const impl Thin) -> Option<*const Dyn>
    where
        Dyn: Pointee<Metadata = DynMetadata<Dyn>>,
    {
        Some(std::ptr::from_raw_parts(ptr, self.vtable?))
    }
}

#[derive_where(Clone, Copy, Debug)]
/// Named or unnamed fields of a [`Struct`].
pub enum Fields<Dyn: ?Sized + 'static = dyn Empty> {
    Named(&'static [(&'static str, Field<Dyn>)]),
    Unnamed(&'static [Field<Dyn>]),
}

#[derive_where(Clone, Copy, Debug)]
/// A field of a [`Struct`] or tuple.
pub struct Field<Dyn: ?Sized + 'static = dyn Empty> {
    pub ty: Type<Dyn>,
    pub offset: usize,
}

#[rustc_comptime]
fn mkfield<'a, Dyn: TryAsDynCompatible<'a> + ?Sized>(id: FieldId) -> Field<Dyn> {
    Field {
        ty: type_of_id::<Dyn>(id.type_id()),
        offset: id.offset(),
    }
}

impl<Dyn: ?Sized> Fields<Dyn> {
    const fn names(self) -> &'static [&'static str] {
        match self {
            Self::Unnamed(_) => &[],
            Self::Named(fields) => {
                let mut out = Vec::with_capacity(fields.len());
                let mut i = 0;
                while i < fields.len() {
                    out.push(fields[i].0);
                    i += 1;
                }
                out.const_make_global()
            }
        }
    }

    const fn unnamed(self) -> &'static [Field<Dyn>] {
        match self {
            Self::Named(fields) => {
                let mut out = Vec::with_capacity(fields.len());
                let mut i = 0;
                while i < fields.len() {
                    out.push(fields[i].1);
                    i += 1;
                }
                out.const_make_global()
            }
            Self::Unnamed(fields) => fields,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum IntWidth {
    Eight = 1,
    Sixteen = 2,
    ThirtyTwo = 4,
    SixtyFour = 8,
    OneTwentyEight = 16,
}

#[derive(Clone, Copy, Debug)]
pub enum FloatWidth {
    Single = 4,
    Double = 8,
}

unsafe fn read<T: Copy>(bytes: &[u8]) -> T {
    unsafe { *(bytes.as_ptr() as *const _) }
}
