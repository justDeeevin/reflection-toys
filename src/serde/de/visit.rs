use super::*;

macro_rules! visit_int {
    ($($fn:ident<$int:ty>)*) => {
        $(fn $fn<E: Error>(self, v: $int) -> Result<Self::Value, E> {
            match self.ty.info {
                TypeInfo::Int { signed, width } => {
                    if v == 0 {
                        self.buf.fill(MaybeUninit::new(0));
                        Ok(())
                    } else if (!signed && v < 0)
                        || ((width as usize) < size_of::<$int>() // filling a smaller int
                            && (
                                (signed && (v < -(1 << (width as $int - 1) /*signed min*/) || v >= 1 << (width as $int - 1) /*signed max*/))
                                || (!signed && v >= 1 << width as $int /*unsigned max (unsigned min is 0 which is checked for above*/)
                            ))
                    {
                        Err(Error::invalid_value(Unexpected::Signed(v as i64), &self))
                    } else {
                        if cfg!(target_endian = "little") {
                            self.buf[..size_of::<$int>()].copy_from_slice(&v.to_ne_bytes().map(MaybeUninit::new));
                        } else {
                            self.buf[self.ty.size.unwrap() - size_of::<$int>()..].copy_from_slice(&v.to_ne_bytes().map(MaybeUninit::new));
                        }
                        Ok(())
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
             match self.ty.info {
                 TypeInfo::Int { signed, width } => {
                     if v == 0 {
                        self.buf.fill(MaybeUninit::new(0));
                        Ok(())
                     } else if width as usize <= size_of::<$int>()
                         && ((signed && v >= 1 << (width as $int - 1))
                             || (!signed && v >= 1 << width as $int))
                     {
                         Err(Error::invalid_value(Unexpected::Unsigned(v as u64), &self))
                     } else {
                        if cfg!(target_endian = "little") {
                            self.buf[..self.ty.size.unwrap()].copy_from_slice(&v.to_ne_bytes().map(MaybeUninit::new));
                        } else {
                            let len = self.buf.len();
                            self.buf[len - self.ty.size.unwrap()..].copy_from_slice(&v.to_ne_bytes().map(MaybeUninit::new));
                        }
                        Ok(())
                     }
                 }
                 _ => Err(Error::invalid_type(Unexpected::Unsigned(v as u64), &self)),
             }
         })*
    }
}

pub struct TypeVisitor<'a, Dyn: ?Sized + 'static> {
    ty: &'a Type<Dyn>,
    buf: &'a mut [MaybeUninit<u8>],
}

impl<Dyn: ?Sized + 'static> Type<Dyn> {
    pub fn visitor<'a>(&'a self, buf: &'a mut [MaybeUninit<u8>]) -> TypeVisitor<'a, Dyn> {
        TypeVisitor { ty: self, buf }
    }
}

impl<Dyn: ?Sized> Expected for TypeInfo<Dyn> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(self.name())
    }
}

impl<'de> Visitor<'de> for TypeVisitor<'_, dyn ErasedDeserialize> {
    type Value = ();

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(self.ty.info.name())
    }

    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self.ty.info {
            TypeInfo::Bool => {
                self.buf[0] = MaybeUninit::new(v as u8);
                Ok(())
            }
            _ => Err(Error::invalid_type(Unexpected::Bool(v), &self)),
        }
    }

    fn visit_i8<E>(self, v: i8) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self.ty.info {
            TypeInfo::Int { signed, .. } => {
                if v == 0 {
                    self.buf.fill(MaybeUninit::new(0));
                    Ok(())
                } else if !signed && v < 0 {
                    Err(Error::invalid_value(Unexpected::Signed(v as i64), &self))
                } else {
                    if cfg!(target_endian = "little") {
                        self.buf[0] = MaybeUninit::new(v as u8);
                    } else {
                        *self.buf.last_mut().unwrap() = MaybeUninit::new(v as u8);
                    }
                    Ok(())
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
        match self.ty.info {
            TypeInfo::Int { signed, width } => {
                if v == 0 {
                    self.buf.fill(MaybeUninit::new(0));
                    Ok(())
                } else if signed && width as u8 == 1 && v > i8::MAX as u8 {
                    Err(Error::invalid_value(Unexpected::Unsigned(v as u64), &self))
                } else {
                    if cfg!(target_endian = "little") {
                        self.buf[0] = MaybeUninit::new(v);
                    } else {
                        *self.buf.last_mut().unwrap() = MaybeUninit::new(v);
                    }
                    Ok(())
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
        match self.ty.info {
            TypeInfo::Float(FloatWidth::Single) => self
                .buf
                .copy_from_slice(&v.to_ne_bytes().map(MaybeUninit::new)),
            TypeInfo::Float(FloatWidth::Double) => self
                .buf
                .copy_from_slice(&(v as f64).to_ne_bytes().map(MaybeUninit::new)),
            _ => return Err(Error::invalid_type(Unexpected::Float(v as f64), &self)),
        }
        Ok(())
    }

    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self.ty.info {
            TypeInfo::Float(FloatWidth::Single) => {
                if v > f32::MAX as f64 || v < f32::MIN as f64 {
                    Err(Error::invalid_value(Unexpected::Float(v), &self))
                } else {
                    self.buf
                        .copy_from_slice(&(v as f32).to_ne_bytes().map(MaybeUninit::new));
                    Ok(())
                }
            }
            TypeInfo::Float(FloatWidth::Double) => {
                self.buf
                    .copy_from_slice(&v.to_ne_bytes().map(MaybeUninit::new));
                Ok(())
            }
            _ => Err(Error::invalid_type(Unexpected::Float(v), &self)),
        }
    }

    fn visit_char<E>(self, v: char) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self.ty.info {
            TypeInfo::Char => {
                self.buf
                    .copy_from_slice(&(v as u32).to_ne_bytes().map(MaybeUninit::new));
                Ok(())
            }
            _ => Err(Error::invalid_type(Unexpected::Char(v), &self)),
        }
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self.ty.info {
            TypeInfo::Char if !v.is_empty() => {
                self.buf.copy_from_slice(
                    &(v.chars().next().unwrap() as u32)
                        .to_ne_bytes()
                        .map(MaybeUninit::new),
                );
                Ok(())
            }
            _ => Err(Error::invalid_type(Unexpected::Str(v), &self)),
        }
    }

    fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self.ty.info {
            TypeInfo::Array(
                Type {
                    info:
                        TypeInfo::Int {
                            signed: false,
                            width: IntWidth::Eight,
                        },
                    ..
                },
                len,
            ) => {
                if v.len() == len {
                    self.buf.copy_from_slice(unsafe {
                        std::slice::from_raw_parts(v.as_ptr() as *const _, v.len())
                    });
                    Ok(())
                } else {
                    Err(Error::invalid_length(v.len(), &self))
                }
            }
            TypeInfo::Tuple(items) => {
                if v.len() == items.len() {
                    for (byte, item) in v.iter().zip(items) {
                        if matches!(
                            item.ty.info,
                            TypeInfo::Int {
                                signed: false,
                                width: IntWidth::Eight,
                            }
                        ) {
                            self.buf[item.offset] = MaybeUninit::new(*byte);
                        } else {
                            return Err(Error::invalid_type(
                                Unexpected::Unsigned(*byte as u64),
                                &item.ty.info,
                            ));
                        }
                    }
                    Ok(())
                } else {
                    Err(Error::invalid_length(v.len(), &self))
                }
            }
            _ => Err(Error::invalid_type(Unexpected::Bytes(v), &self)),
        }
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: Error,
    {
        match self.ty.info {
            TypeInfo::Tuple([])
            | TypeInfo::Struct(Struct {
                fields: Fields::Unnamed([]),
                ..
            }) => Ok(()),
            _ => Err(Error::invalid_type(Unexpected::Unit, &self)),
        }
    }

    fn visit_newtype_struct<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        match self.ty.info {
            TypeInfo::Struct(Struct {
                fields: Fields::Unnamed([field]),
                ..
            }) => {
                deserialize_type(field.ty, &mut self.buf[field.offset..], deserializer)?;
                Ok(())
            }
            _ => Err(Error::invalid_type(Unexpected::NewtypeStruct, &self)),
        }
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        match self.ty.info {
            TypeInfo::Tuple(items) => {
                for field in items {
                    seq.next_element_seed(DeserializeAnyBytes::new(field, self.buf))?;
                }
                Ok(())
            }
            TypeInfo::Struct(s) => {
                for field in s.fields.unnamed() {
                    seq.next_element_seed(DeserializeAnyBytes::new(field, self.buf))?;
                }
                Ok(())
            }
            TypeInfo::Array(element, len) => {
                let size = element.size.unwrap();
                for i in 0..len {
                    let offset = i * size;
                    seq.next_element_seed(DeserializeAnyBytes {
                        ty: element,
                        buf: &mut self.buf[offset..offset + size],
                    })?;
                }
                Ok(())
            }
            _ => Err(Error::invalid_type(Unexpected::Seq, &self)),
        }
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        match self.ty.info {
            TypeInfo::Struct(Struct {
                fields: Fields::Named { fields, names },
                ..
            }) => {
                let indices = names
                    .iter()
                    .enumerate()
                    .map(|(index, name)| (*name, index))
                    .collect::<HashMap<_, _>>();
                let mut used_fields = HashSet::<&'static str>::default();

                while let Some(field) = map.next_key::<String>()? {
                    if let Some(field) = used_fields.get(field.as_str()) {
                        return Err(Error::duplicate_field(field));
                    }
                    let Some(index) = indices.get(field.as_str()) else {
                        return Err(Error::unknown_field(&field, names));
                    };
                    used_fields.insert(names[*index]);
                    map.next_value_seed(DeserializeAnyBytes::new(&fields[*index], self.buf))?
                }

                if used_fields.len() == fields.len() {
                    Ok(())
                } else {
                    Err(Error::missing_field(
                        names
                            .iter()
                            .copied()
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

#[cfg(test)]
mod test {
    use crate::{serde::de::ErasedDeserialize, *};
    use ::serde::de::Visitor;
    use serde_json::Error;
    use std::mem::MaybeUninit;

    type Int = i32;
    type Uint = u32;

    const INT_TYPE: Type<dyn ErasedDeserialize> = Type::of::<Int>();
    const UINT_TYPE: Type<dyn ErasedDeserialize> = Type::of::<Uint>();

    #[test]
    fn visit_smaller_int() {
        let mut bytes = [MaybeUninit::new(0); size_of::<Int>()];
        INT_TYPE
            .visitor(&mut bytes)
            .visit_i16::<Error>(1)
            .expect("visitor error");
        assert_eq!(
            Int::from_ne_bytes(bytes.map(|v| unsafe { v.assume_init() })),
            1
        );
    }

    #[test]
    fn visit_unexpected_negative() {
        let mut bytes = [MaybeUninit::new(0); size_of::<Uint>()];
        let res = UINT_TYPE.visitor(&mut bytes).visit_i16::<Error>(-1);
        assert!(
            res.is_err(),
            "value was {}",
            Uint::from_ne_bytes(bytes.map(|v| unsafe { v.assume_init() }))
        );
    }

    #[test]
    fn visit_too_large_int() {
        let mut bytes = [MaybeUninit::new(0); size_of::<Int>()];
        let res = INT_TYPE
            .visitor(&mut bytes)
            .visit_i64::<Error>(Int::MAX as i64 + 1);
        assert!(
            res.is_err(),
            "value was {}",
            Int::from_ne_bytes(bytes.map(|v| unsafe { v.assume_init() }))
        );
    }
}
