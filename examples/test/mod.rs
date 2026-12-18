pub struct Test {
    tuple: (u8, i8),
    array: [Enum; 4],
    slice: &'static [f32],
    str: &'static str,
    ptr: &'static Unit,
    newtype: Newtype,
    tuple_struct: Tuple,
}

impl Default for Test {
    fn default() -> Self {
        Self {
            tuple: (1, 2),
            array: [
                Enum::Unit,
                Enum::Newtype(true),
                Enum::Tuple(3, 4),
                Enum::Struct { one: 5, two: 6 },
            ],
            slice: &[7.0, 8.0],
            str: "droddyrox",
            ptr: &Unit,
            newtype: Newtype('9'),
            tuple_struct: Tuple(10, 11),
        }
    }
}

struct Newtype(char);

struct Tuple(u64, i64);

struct Unit;

enum Enum {
    Unit,
    Newtype(bool),
    Tuple(u16, i16),
    Struct { one: u32, two: i32 },
}
