pub struct Test {
    tuple: (u8, i8),
    // array: [f32; 2],
    vec: Vec<f32>,
    slice: &'static [Enum],
    str: &'static str,
    ptr: &'static Unit,
    newtype: Newtype,
    tuple_struct: Tuple,
}

impl Default for Test {
    fn default() -> Self {
        Self {
            tuple: (1, 2),
            // array: [3.0, 4.0],
            vec: vec![3.0, 4.0],
            slice: &[
                Enum::Unit,
                Enum::Newtype(false),
                Enum::Tuple(5, 6),
                Enum::Struct { one: 7, two: 8 },
            ],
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

pub struct OwnedTest {
    tuple: (u8, i8),
    // array: [Enum; 4],
    string: String,
    newtype: Newtype,
    tuple_struct: Tuple,
    unit: Unit,
}
