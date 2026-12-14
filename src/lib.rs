#![allow(internal_features)]
#![feature(
    const_heap,
    const_trait_impl,
    const_cmp,
    rustc_attrs,
    freeze,
    type_info
)]

use std::{
    any::TypeId,
    mem::type_info::{FieldId, TypeKind, VariantId},
};

pub mod serde;

// TODO: custom behavior
#[allow(unpredictable_function_pointer_comparisons)]
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Type {
    Tuple(&'static [Field]),
    Array(&'static Self, usize),
    Slice(&'static Self),
    Struct(Struct),
    Enum {
        name: &'static str,
        variants: &'static [(VariantId, Struct)],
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
    Pointer(&'static Self),
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub struct Struct {
    pub name: &'static str,
    pub fields: Fields,
}

#[rustc_comptime]
fn make_global<T: std::marker::Freeze>(v: T) -> &'static T {
    &vec![v].const_make_global()[0]
}

#[rustc_comptime]
fn type_of_id(id: TypeId) -> Type {
    match id.info() {
        TypeKind::Tuple => Type::Tuple(unnamed_fields(id, 0)),
        TypeKind::Array => Type::Array(
            make_global(type_of_id(id.element_ty().unwrap())),
            id.array_len(),
        ),
        TypeKind::Slice => Type::Slice(make_global(type_of_id(id.element_ty().unwrap()))),
        TypeKind::Struct => Type::Struct(fields(id, 0)),
        TypeKind::Enum => {
            let mut variants = Vec::with_capacity(id.variants());
            let mut index = 0;
            while index < id.variants() {
                variants.push((id.variant(index), fields(id, index)));
                index += 1;
            }
            Type::Enum {
                name: id.name(),
                variants: variants.const_make_global(),
                getter: id.variant_getter(),
            }
        }
        TypeKind::Bool => Type::Bool,
        TypeKind::Char => Type::Char,
        TypeKind::Int => Type::Int {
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
        TypeKind::Float => Type::Float(match id.size() {
            Some(2) => panic!("f16 is unsupported"),
            Some(4) => FloatWidth::Single,
            Some(8) => FloatWidth::Double,
            Some(16) => panic!("f128 is unsupported"),
            _ => panic!("bad float size"),
        }),
        TypeKind::Str => Type::Str,
        TypeKind::Reference | TypeKind::Pointer => {
            Type::Pointer(make_global(type_of_id(id.points_to().unwrap())))
        }
        _ => panic!("unsupported type"),
    }
}

#[rustc_comptime]
fn unnamed_fields(id: TypeId, variant: usize) -> &'static [Field] {
    let mut fields = Vec::with_capacity(id.fields(variant));
    let mut index = 0;
    while index < id.fields(0) {
        fields.push(mkfield(id.field(variant, index)));
        index += 1;
    }
    fields.const_make_global()
}

#[rustc_comptime]
fn named_fields(id: TypeId, variant: usize) -> &'static [(&'static str, Field)] {
    let mut fields = Vec::with_capacity(id.fields(variant));
    let mut index = 0;
    while index < id.fields(0) {
        let field = id.field(variant, index);
        fields.push((field.name(), mkfield(field)));
        index += 1;
    }
    fields.const_make_global()
}

#[rustc_comptime]
fn fields(id: TypeId, variant: usize) -> Struct {
    let fields = if id.fields(variant) == 0 {
        Fields::Unnamed(&[])
    } else if id.field(variant, 0).name() == "0" {
        Fields::Unnamed(unnamed_fields(id, variant))
    } else {
        Fields::Named(named_fields(id, variant))
    };
    Struct {
        name: id.name(),
        fields,
    }
}

impl Type {
    pub const UNIT: Type = Type::Tuple(&[]);

    pub const fn of<T: 'static>() -> Self {
        const { type_of_id(TypeId::of::<T>()) }
    }

    pub const fn size(self) -> Option<usize> {
        match self {
            Self::Tuple(items) => {
                let mut out = 0;
                let mut i = 0;
                while i < items.len() {
                    out += items[i].ty.size().unwrap();
                    i += 1;
                }
                Some(out)
            }
            Self::Array(element, len) => Some(len * element.size().unwrap()),
            Self::Struct(s) => {
                let types = s.fields.types();
                let mut out = 0;
                let mut i = 0;
                while i < types.len() {
                    out += types[i].size().unwrap();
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
            Self::Pointer(at) => Some(size_of::<usize>() * (1 + at.size().is_none() as usize)),
            Self::Slice(_) | Self::Str => None,
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Fields {
    Named(&'static [(&'static str, Field)]),
    Unnamed(&'static [Field]),
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub struct Field {
    pub ty: Type,
    pub offset: usize,
}

#[rustc_comptime]
fn mkfield(id: FieldId) -> Field {
    Field {
        ty: type_of_id(id.type_id()),
        offset: id.offset(),
    }
}

impl Fields {
    const fn types(self) -> &'static [Type] {
        match self {
            Self::Named(fields) => {
                let mut out = Vec::with_capacity(fields.len());
                let mut i = 0;
                while i < fields.len() {
                    out.push(fields[i].1.ty);
                    i += 1;
                }
                out.const_make_global()
            }
            Self::Unnamed(fields) => {
                let mut out = Vec::with_capacity(fields.len());
                let mut i = 0;
                while i < fields.len() {
                    out.push(fields[i].ty);
                    i += 1;
                }
                out.const_make_global()
            }
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum IntWidth {
    Eight = 1,
    Sixteen = 2,
    ThirtyTwo = 4,
    SixtyFour = 8,
    OneTwentyEight = 16,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum FloatWidth {
    Single = 4,
    Double = 8,
}
