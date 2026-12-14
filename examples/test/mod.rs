pub struct Test {
    tuple: (u8, i8),
    array: [f32; 2],
    slice: &'static [char],
    str: &'static str,
    ptr: &'static Unit,
    newtype: Newtype,
    tuple_struct: Tuple,
}

impl Default for Test {
    fn default() -> Self {
        Self {
            tuple: (1, 2),
            array: [3.0, 4.0],
            slice: &['5', '6'],
            str: "droddyrox",
            ptr: &Unit,
            newtype: Newtype(()),
            tuple_struct: Tuple(7, 8),
        }
    }
}

struct Newtype(());

struct Tuple(u64, i64);

struct Unit;

enum Enum {
    Unit,
    Newtype(bool),
    Tuple(u16, i16),
    Struct { one: u32, two: i32 },
}
