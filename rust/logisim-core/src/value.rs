//! Four-state bus values (0, 1, unknown, error), up to 64 bits wide.
//!
//! Mirrors `com.cburch.logisim.data.Value`, but is a plain `Copy` struct
//! instead of an interned heap object.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Value {
    pub error: u64,
    pub unknown: u64,
    pub value: u64,
    pub width: u32,
}

#[inline(always)]
pub fn mask(width: u32) -> u64 {
    if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

impl Value {
    pub const FALSE: Value = Value { error: 0, unknown: 0, value: 0, width: 1 };
    pub const TRUE: Value = Value { error: 0, unknown: 0, value: 1, width: 1 };
    pub const UNKNOWN: Value = Value { error: 0, unknown: 1, value: 0, width: 1 };
    pub const ERROR: Value = Value { error: 1, unknown: 0, value: 0, width: 1 };

    /// Normalising constructor: error wins over unknown, which wins over value.
    #[inline]
    pub fn new(width: u32, error: u64, unknown: u64, value: u64) -> Value {
        let m = mask(width);
        let error = error & m;
        let unknown = unknown & m & !error;
        Value { error, unknown, value: value & m & !unknown & !error, width }
    }
    #[inline]
    pub fn known(width: u32, value: u64) -> Value {
        Value { error: 0, unknown: 0, value: value & mask(width), width }
    }
    #[inline]
    pub fn unknown(width: u32) -> Value {
        Value { error: 0, unknown: mask(width), value: 0, width }
    }
    #[inline]
    pub fn error(width: u32) -> Value {
        Value { error: mask(width), unknown: 0, value: 0, width }
    }
    #[inline]
    pub fn bit(b: bool) -> Value {
        if b {
            Value::TRUE
        } else {
            Value::FALSE
        }
    }
    #[inline]
    pub fn is_fully_defined(&self) -> bool {
        self.width > 0 && (self.error | self.unknown) == 0
    }
    #[inline]
    pub fn is_error(&self) -> bool {
        self.error != 0
    }
    /// True when all bits are unknown; also true for the zero-width value.
    #[inline]
    pub fn is_unknown(&self) -> bool {
        self.error == 0 && self.unknown == mask(self.width)
    }
    /// The unsigned value, or all ones when any bit is not 0/1.
    #[inline]
    pub fn to_u64(self) -> u64 {
        if (self.error | self.unknown) != 0 {
            u64::MAX
        } else {
            self.value
        }
    }
    #[inline]
    pub fn to_i64(self) -> i64 {
        if (self.error | self.unknown) != 0 {
            return -1;
        }
        if self.width == 0 {
            return self.value as i64;
        }
        let s = 64 - self.width;
        ((self.value << s) as i64) >> s
    }
    #[inline]
    pub fn get(&self, i: u32) -> Value {
        if i >= self.width {
            return Value::ERROR;
        }
        Value { error: self.error >> i & 1, unknown: self.unknown >> i & 1, value: self.value >> i & 1, width: 1 }
    }
    pub fn from_bits(bits: &[Value]) -> Value {
        let (mut e, mut u, mut v) = (0, 0, 0);
        for (i, b) in bits.iter().enumerate() {
            e |= (b.error & 1) << i;
            u |= (b.unknown & 1) << i;
            v |= (b.value & 1) << i;
        }
        Value::new(bits.len() as u32, e, u, v)
    }
    pub fn bits(&self) -> Vec<Value> {
        (0..self.width).map(|i| self.get(i)).collect()
    }
    #[inline]
    pub fn not(self) -> Value {
        if self.width == 0 {
            return Value::ERROR;
        }
        Value::new(self.width, self.error | self.unknown, 0, !self.value)
    }
    #[inline]
    pub fn and(self, o: Value) -> Value {
        let falses = !(self.value | self.error | self.unknown) | !(o.value | o.error | o.unknown);
        Value::new(
            self.width.max(o.width),
            (self.error | o.error | self.unknown | o.unknown) & !falses,
            0,
            self.value & o.value,
        )
    }
    #[inline]
    pub fn or(self, o: Value) -> Value {
        let trues = self.value | o.value;
        Value::new(self.width.max(o.width), (self.error | o.error | self.unknown | o.unknown) & !trues, 0, trues)
    }
    #[inline]
    pub fn xor(self, o: Value) -> Value {
        if self.width <= 1 && o.width <= 1 && (self.width == 0 || o.width == 0) {
            return Value::ERROR;
        }
        Value::new(self.width.max(o.width), self.error | o.error | self.unknown | o.unknown, 0, self.value ^ o.value)
    }
    /// Resolution of two drivers on the same net (equal widths).
    #[inline]
    pub fn combine(self, o: Value) -> Value {
        if self.width == 0 {
            return o;
        }
        if o.width == 0 {
            return self;
        }
        let disagree = (self.value ^ o.value) & !(self.unknown | o.unknown);
        Value::new(self.width, self.error | o.error | disagree, self.unknown & o.unknown, self.value | o.value)
    }
    pub fn extend(self, new_width: u32, fill: Value) -> Value {
        if self.width == new_width {
            return self;
        }
        let hi = !mask(self.width);
        let (mut e, mut u, mut v) = (self.error, self.unknown, self.value);
        match fill {
            Value::ERROR => e |= hi,
            Value::FALSE => {}
            Value::TRUE => v |= hi,
            _ => u |= hi,
        }
        Value::new(new_width, e, u, v)
    }

    fn bit_char(&self, i: u32) -> char {
        if self.error >> i & 1 != 0 {
            'E'
        } else if self.unknown >> i & 1 != 0 {
            'U'
        } else if self.value >> i & 1 != 0 {
            '1'
        } else {
            '0'
        }
    }
    pub fn to_binary_string(&self) -> String {
        if self.width == 0 {
            return "-".into();
        }
        (0..self.width).rev().map(|i| self.bit_char(i)).collect()
    }
    /// Binary with a blank between groups of four bits.
    pub fn to_grouped_string(&self) -> String {
        if self.width == 0 {
            return "-".into();
        }
        let mut s = String::new();
        for i in (0..self.width).rev() {
            s.push(self.bit_char(i));
            if i % 4 == 0 && i != 0 {
                s.push(' ');
            }
        }
        s
    }
    pub fn to_hex_string(&self) -> String {
        if self.width <= 1 {
            return self.to_binary_string();
        }
        (0..(self.width + 3) / 4)
            .rev()
            .map(|k| {
                let top = (4 * k + 4).min(self.width);
                for i in (4 * k..top).rev() {
                    let c = self.bit_char(i);
                    if c == 'E' || c == 'U' {
                        return c;
                    }
                }
                char::from_digit((self.value >> (4 * k) & 15) as u32, 16).unwrap()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const F: Value = Value::FALSE;
    const T: Value = Value::TRUE;
    const U: Value = Value::UNKNOWN;
    const E: Value = Value::ERROR;

    #[test]
    fn one_bit_tables() {
        for x in [F, T, U, E] {
            assert_eq!(x.and(F), F);
            assert_eq!(F.and(x), F);
            assert_eq!(x.or(T), T);
            assert_eq!(T.or(x), T);
            assert_eq!(x.combine(U), x);
            assert_eq!(x.combine(E), E);
            assert_eq!(x.xor(U), E);
        }
        assert_eq!(T.and(U), E);
        assert_eq!(F.or(U), E);
        assert_eq!(U.not(), E);
        assert_eq!(T.combine(F), E);
        assert_eq!(T.xor(F), T);
        assert_eq!(Value::default().xor(T), E);
    }
    #[test]
    fn formatting() {
        let v = Value::new(6, 0b100000, 0b000100, 0b010011);
        assert_eq!(v.to_binary_string(), "E10U11");
        assert_eq!(v.to_grouped_string(), "E1 0U11");
        assert_eq!(v.to_hex_string(), "EU");
        assert_eq!(Value::known(12, 0xa5).to_hex_string(), "0a5");
        assert_eq!(Value::default().to_grouped_string(), "-");
    }
    #[test]
    fn signed_and_extend() {
        assert_eq!(Value::known(4, 0xf).to_i64(), -1);
        assert_eq!(Value::known(64, u64::MAX).to_i64(), -1);
        assert_eq!(Value::known(4, 0x9).extend(8, T), Value::known(8, 0xf9));
        assert_eq!(Value::known(8, 0xf9).extend(4, T), Value::known(4, 9));
    }
}
