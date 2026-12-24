//! The 74xx and 4000 series chips of the TTL library: packages and behaviour.
//!
//! Inputs and outputs are addressed by port index. Ports follow the pins of the
//! package, leaving out power and unconnected pins. With `VccGndPorts` the
//! ground and supply pins come last.

use crate::value::Value;

const F: Value = Value::FALSE;
const T: Value = Value::TRUE;
const U: Value = Value::UNKNOWN;
const E: Value = Value::ERROR;

#[derive(Debug)]
pub struct Chip {
    pub id: u32,
    pub pins: u8,
    /// Size across the rows of pins.
    pub height: i32,
    pub vcc: u8,
    pub gnd: u8,
    pub outputs: &'static [u8],
    pub inouts: &'static [u8],
    pub unused: &'static [u8],
}

#[allow(clippy::too_many_arguments)]
const fn chip(
    id: u32,
    pins: u8,
    height: i32,
    vcc: u8,
    gnd: u8,
    outputs: &'static [u8],
    inouts: &'static [u8],
    unused: &'static [u8],
) -> Chip {
    Chip { id, pins, height, vcc, gnd, outputs, inouts, unused }
}

/// Everything but the 74123, whose pulses last for some real time.
#[rustfmt::skip]
static CHIPS: &[Chip] = &[
    // id, pins, height, supply, ground, outputs, bidirectional, unconnected
    chip(7400, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(7402, 14, 60, 14, 7, &[1, 4, 10, 13], &[], &[]),
    chip(7404, 14, 60, 14, 7, &[2, 4, 6, 8, 10, 12], &[], &[]),
    chip(7405, 14, 60, 14, 7, &[2, 4, 6, 8, 10, 12], &[], &[]),
    chip(7408, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(7410, 14, 60, 14, 7, &[6, 8, 12], &[], &[]),
    chip(7411, 14, 60, 14, 7, &[6, 8, 12], &[], &[]),
    chip(7413, 14, 60, 14, 7, &[6, 8], &[], &[3, 11]),
    chip(7414, 14, 60, 14, 7, &[2, 4, 6, 8, 10, 12], &[], &[]),
    chip(7418, 14, 60, 14, 7, &[6, 8], &[], &[3, 11]),
    chip(7419, 14, 60, 14, 7, &[2, 4, 6, 8, 10, 12], &[], &[]),
    chip(7420, 14, 60, 14, 7, &[6, 8], &[], &[3, 11]),
    chip(7421, 14, 60, 14, 7, &[6, 8], &[], &[3, 11]),
    chip(7424, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(7427, 14, 60, 14, 7, &[6, 8, 12], &[], &[]),
    chip(7430, 14, 60, 14, 7, &[8], &[], &[9, 10, 13]),
    chip(7432, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(7434, 14, 60, 14, 7, &[2, 4, 6, 8, 10, 12], &[], &[]),
    chip(7436, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(7438, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(7442, 16, 60, 16, 8, &[1, 2, 3, 4, 5, 6, 7, 9, 10, 11], &[], &[]),
    chip(7443, 16, 60, 16, 8, &[1, 2, 3, 4, 5, 6, 7, 9, 10, 11], &[], &[]),
    chip(7444, 16, 60, 16, 8, &[1, 2, 3, 4, 5, 6, 7, 9, 10, 11], &[], &[]),
    chip(7447, 16, 60, 16, 8, &[9, 10, 11, 12, 13, 14, 15], &[4], &[]),
    chip(7451, 14, 60, 14, 7, &[6, 8], &[], &[11, 12]),
    chip(7454, 14, 60, 14, 7, &[8], &[], &[6, 11, 12]),
    chip(7458, 14, 60, 14, 7, &[6, 8], &[], &[]),
    chip(7464, 14, 70, 14, 7, &[8], &[], &[]),
    chip(7474, 14, 60, 14, 7, &[5, 6, 8, 9], &[], &[]),
    chip(7476, 16, 60, 5, 13, &[10, 11, 14, 15], &[], &[]),
    chip(7485, 16, 60, 16, 8, &[5, 6, 7], &[], &[]),
    chip(7486, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(7487, 14, 60, 14, 7, &[3, 6, 9, 12], &[], &[4, 11]),
    chip(7493, 14, 60, 5, 10, &[8, 9, 11, 12], &[], &[4, 6, 7, 13]),
    chip(74107, 14, 60, 14, 7, &[2, 3, 5, 6], &[], &[]),
    chip(74125, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(74132, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
    chip(74138, 16, 60, 16, 8, &[7, 9, 10, 11, 12, 13, 14, 15], &[], &[]),
    chip(74139, 16, 60, 16, 8, &[4, 5, 6, 7, 9, 10, 11, 12], &[], &[]),
    chip(74148, 16, 60, 16, 8, &[6, 7, 9, 14, 15], &[], &[]),
    chip(74151, 16, 60, 16, 8, &[5, 6], &[], &[]),
    chip(74153, 16, 80, 16, 8, &[7, 9], &[], &[]),
    chip(74157, 16, 60, 16, 8, &[4, 7, 9, 12], &[], &[]),
    chip(74158, 16, 60, 16, 8, &[4, 7, 9, 12], &[], &[]),
    chip(74161, 16, 60, 16, 8, &[11, 12, 13, 14, 15], &[], &[]),
    chip(74163, 16, 60, 16, 8, &[11, 12, 13, 14, 15], &[], &[]),
    chip(74164, 14, 60, 14, 7, &[3, 4, 5, 6, 10, 11, 12, 13], &[], &[]),
    chip(74165, 16, 60, 16, 8, &[7, 9], &[], &[]),
    chip(74166, 16, 60, 16, 8, &[13], &[], &[]),
    chip(74173, 16, 60, 16, 8, &[3, 4, 5, 6], &[], &[]),
    chip(74175, 16, 60, 16, 8, &[2, 3, 6, 7, 10, 11, 14, 15], &[], &[]),
    chip(74181, 24, 60, 24, 12, &[9, 10, 11, 13, 14, 15, 16, 17], &[], &[]),
    chip(74182, 16, 60, 16, 8, &[7, 9, 10, 11, 12], &[], &[]),
    chip(74190, 16, 60, 16, 8, &[2, 3, 6, 7, 12, 13], &[], &[]),
    chip(74192, 16, 60, 16, 8, &[2, 3, 6, 7, 12, 13], &[], &[]),
    chip(74193, 16, 60, 16, 8, &[2, 3, 6, 7, 12, 13], &[], &[]),
    chip(74194, 16, 60, 16, 8, &[12, 13, 14, 15], &[], &[]),
    chip(74240, 20, 60, 20, 10, &[3, 5, 7, 9, 12, 14, 16, 18], &[], &[]),
    chip(74241, 20, 60, 20, 10, &[3, 5, 7, 9, 12, 14, 16, 18], &[], &[]),
    chip(74244, 20, 60, 20, 10, &[3, 5, 7, 9, 12, 14, 16, 18], &[], &[]),
    chip(74245, 20, 60, 20, 10, &[], &[2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18], &[]),
    chip(74257, 16, 60, 16, 8, &[4, 7, 9, 12], &[], &[]),
    chip(74259, 16, 60, 16, 8, &[4, 5, 6, 7, 9, 10, 11, 12], &[], &[]),
    chip(74266, 14, 60, 14, 7, &[3, 4, 10, 11], &[], &[]),
    chip(74273, 20, 80, 20, 10, &[2, 5, 6, 9, 12, 15, 16, 19], &[], &[]),
    chip(74283, 16, 60, 16, 8, &[1, 4, 9, 10, 13], &[], &[]),
    chip(74299, 20, 60, 20, 10, &[4, 5, 6, 7, 8, 13, 14, 15, 16, 17], &[], &[]),
    chip(74374, 20, 60, 20, 10, &[2, 5, 6, 9, 12, 15, 16, 19], &[], &[]),
    chip(74365, 16, 60, 16, 8, &[3, 5, 7, 9, 11, 13], &[], &[]),
    chip(74377, 20, 80, 20, 10, &[2, 5, 6, 9, 12, 15, 16, 19], &[], &[]),
    chip(74381, 20, 60, 20, 10, &[8, 9, 11, 12, 13, 14], &[], &[]),
    chip(74393, 14, 60, 14, 7, &[3, 4, 5, 6, 8, 9, 10, 11], &[], &[]),
    chip(74390, 16, 60, 16, 8, &[3, 5, 6, 7, 9, 10, 11, 13], &[], &[]),
    chip(74541, 20, 60, 20, 10, &[11, 12, 13, 14, 15, 16, 17, 18], &[], &[]),
    chip(74594, 16, 60, 16, 8, &[1, 2, 3, 4, 5, 6, 7, 9, 15], &[], &[]),
    chip(74595, 16, 60, 16, 8, &[1, 2, 3, 4, 5, 6, 7, 9, 15], &[], &[]),
    chip(74640, 20, 60, 20, 10, &[], &[2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18], &[]),
    chip(74670, 16, 60, 16, 8, &[6, 7, 9, 10], &[], &[]),
    chip(74688, 20, 60, 20, 10, &[19], &[], &[]),
    chip(744017, 16, 60, 16, 8, &[1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12], &[], &[]),
    chip(744060, 16, 60, 16, 8, &[1, 2, 3, 4, 5, 6, 7, 13, 14, 15], &[], &[9, 10]),
    chip(744094, 16, 60, 16, 8, &[4, 5, 6, 7, 9, 10, 11, 12, 13, 14], &[], &[]),
    chip(744075, 14, 60, 14, 7, &[6, 9, 10], &[], &[]),
    chip(747266, 14, 60, 14, 7, &[3, 6, 8, 11], &[], &[]),
];

pub fn find(name: &str) -> Option<&'static Chip> {
    let id = name.parse().ok()?;
    CHIPS.iter().find(|c| c.id == id)
}

/// No output takes longer than this.
pub const MAX_DELAY: u32 = 8;
pub const MAX_PORTS: usize = 24;

/// Contents of a chip.
#[derive(Clone, Debug)]
pub struct Mem {
    clocks: [Value; 4],
    bits: [Value; 17],
}

impl Mem {
    pub fn new(chip: &Chip) -> Mem {
        let mut bits = [F; 17];
        if matches!(chip.id, 74192 | 74193) {
            // carry and borrow, active low
            (bits[4], bits[5]) = (T, T);
        }
        Mem { clocks: [F; 4], bits }
    }
    /// Notes the level of a clock input. Returns whether it (rose, fell).
    fn edge(&mut self, clock: usize, level: Value) -> (bool, bool) {
        if level.width == 0 {
            return (false, false);
        }
        let old = std::mem::replace(&mut self.clocks[clock], level);
        (old == F && level == T, old == T && level == F)
    }
    fn rose(&mut self, clock: usize, level: Value) -> bool {
        self.edge(clock, level).0
    }
    fn fell(&mut self, clock: usize, level: Value) -> bool {
        self.edge(clock, level).1
    }
    fn number(&self, len: usize) -> i64 {
        Value::from_bits(&self.bits[..len]).to_u64() as i64
    }
    fn store(&mut self, from: usize, len: usize, v: i64) {
        for k in 0..len {
            self.bits[from + k] = Value::bit(v >> k & 1 != 0);
        }
    }
    /// Counts up; undefined bits spoil the whole counter.
    fn count(&mut self, from: usize, len: usize, modulus: u64) {
        let bits = &mut self.bits[from..from + len];
        if bits.contains(&E) {
            bits.fill(E);
        } else if bits.contains(&U) {
            bits.fill(U);
        } else {
            let n = (Value::from_bits(bits).value + 1) % modulus;
            self.store(from, len, n as i64);
        }
    }
    /// Puts `v` into bit 0 and moves the others one up.
    fn shift_up(&mut self, len: usize, v: Value) {
        self.bits.copy_within(0..len - 1, 1);
        self.bits[0] = v;
    }
    /// Puts `v` into the last bit and moves the others one down.
    fn shift_down(&mut self, len: usize, v: Value) {
        self.bits.copy_within(1..len, 0);
        self.bits[len - 1] = v;
    }
}

/// Outputs set during one evaluation: port, value, delay.
pub struct Outputs {
    list: [(u8, Value, u8); MAX_PORTS],
    len: usize,
}

impl Outputs {
    fn set(&mut self, port: usize, v: Value, delay: u8) {
        self.list[self.len] = (port as u8, v, delay);
        self.len += 1;
    }
    pub fn iter(&self) -> impl Iterator<Item = (usize, Value, u32)> + '_ {
        self.list[..self.len].iter().map(|&(port, v, delay)| (port as usize, v, delay as u32))
    }
}

/// A value stored together with other bits. The original throws an exception
/// if it comes from an unconnected input; here such an input is unknown.
fn stored(v: Value) -> Value {
    if v.width == 0 {
        U
    } else {
        v
    }
}

/// The number on some inputs, lowest bit first. Only a clean 1 counts.
fn number(i: &[Value], ports: &[usize]) -> i64 {
    ports.iter().enumerate().map(|(k, &p)| i64::from(i[p] == T) << k).sum()
}

/// Same, but like in the original an undefined input counts as -1.
fn loose_number(i: &[Value], ports: &[usize]) -> i64 {
    ports.iter().enumerate().map(|(k, &p)| (i[p].to_u64() as i64) << k).sum()
}

fn all(i: &[Value], ports: &[usize]) -> Value {
    ports[1..].iter().fold(i[ports[0]], |v, &p| v.and(i[p]))
}

fn any(i: &[Value], ports: &[usize]) -> Value {
    ports[1..].iter().fold(i[ports[0]], |v, &p| v.or(i[p]))
}

/// Four gates with two inputs each: output, input, input.
type Quad = [(usize, usize, usize); 4];
const QUAD: Quad = [(2, 1, 0), (5, 4, 3), (6, 7, 8), (9, 10, 11)];
const QUAD_02: Quad = [(0, 1, 2), (3, 4, 5), (8, 7, 6), (11, 10, 9)];
const QUAD_266: Quad = [(2, 0, 1), (3, 4, 5), (8, 6, 7), (9, 10, 11)];
/// Six gates with one input: output, input.
const HEX: [(usize, usize); 6] = [(1, 0), (3, 2), (5, 4), (6, 7), (8, 9), (10, 11)];

/// The segments g to a that are lit for each code of a 7447.
#[rustfmt::skip]
const SEGMENTS: [u8; 16] = [
    0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111100, 0b0000111,
    0b1111111, 0b1100111, 0b1011000, 0b1001100, 0b1100010, 0b1101001, 0b1111000, 0b0000000,
];

/// One output of an AND-OR-INVERT array: each product names the inputs it needs.
fn pal(inputs: u32, products: &[u32]) -> bool {
    !products.iter().any(|p| inputs & p == *p)
}

/// The same array for four bits. The masks are those of bit 0; the lower two
/// digits select one bit out of each group of four, `common` holds the rest.
fn pal4(inputs: u32, products: &[(u32, u32)]) -> u32 {
    let bit =
        |k: u32| products.iter().any(|&(per_bit, common)| inputs & (per_bit << k | common) == (per_bit << k | common));
    (0..4).map(|k| u32::from(!bit(k)) << k).sum()
}

fn flip(v: Value) -> Value {
    if v == T {
        F
    } else if v == F {
        T
    } else if v == E {
        E
    } else {
        U
    }
}

/// Next state of a JK flip-flop that agrees with every reading of undefined
/// inputs, if there is one.
fn jk(now: Value, j: Value, k: Value) -> Value {
    let next = |j, k| match (j, k) {
        (true, true) => flip(now),
        (true, false) => T,
        (false, true) => F,
        _ => now,
    };
    let readings = |v: Value| [v == T, v != F];
    let first = next(readings(j)[0], readings(k)[0]);
    let agreed = readings(j).iter().all(|&j| readings(k).iter().all(|&k| next(j, k) == first));
    if agreed {
        first
    } else if j == E || k == E {
        E
    } else {
        U
    }
}

/// Evaluates `f` for all readings of the undefined sources and returns the bits
/// of the result on which they agree. The others are errors if a source is one.
fn agree(sources: &[Value], width: usize, f: impl Fn(u32) -> u32) -> [Value; 4] {
    let known = sources.iter().enumerate().fold(0, |m, (k, &v)| m | u32::from(v == T) << k);
    let open = sources.iter().enumerate().fold(0, |m, (k, &v)| m | u32::from(v != T && v != F) << k);
    let first = f(known);
    let (mut differ, mut subset) = (0, open);
    while subset != 0 {
        differ |= f(known | subset) ^ first;
        subset = (subset - 1) & open;
    }
    let mut bits = [F; 4];
    for (k, b) in bits.iter_mut().enumerate().take(width) {
        *b = match (differ >> k & 1 != 0, sources.contains(&E)) {
            (true, true) => E,
            (true, false) => U,
            _ => Value::bit(first >> k & 1 != 0),
        };
    }
    bits
}

/// Computes the outputs of a chip from the values on its ports.
pub fn eval(chip: &Chip, powered: bool, m: &mut Mem, i: &[Value]) -> Outputs {
    let mut out = Outputs { list: [(0, U, 0); MAX_PORTS], len: 0 };
    let o = &mut out;
    if !powered {
        let mut port = 0;
        for pin in 1..=chip.pins {
            if pin == chip.vcc || pin == chip.gnd || chip.unused.contains(&pin) {
                continue;
            }
            if chip.outputs.contains(&pin) || chip.id == 74640 && chip.inouts.contains(&pin) {
                o.set(port, U, 1);
            }
            port += 1;
        }
        return out;
    }
    // Port of a pin, for packages without unconnected pins.
    let p = |pin: usize| if pin < chip.gnd as usize { pin - 1 } else { pin - 2 };
    let high = |pin: usize| i[p(pin)] == T;
    let low = |pin: usize| i[p(pin)] == F;
    match chip.id {
        7400 | 7424 | 74132 => QUAD.iter().for_each(|&(y, a, b)| o.set(y, i[a].and(i[b]).not(), 1)),
        7402 => QUAD_02.iter().for_each(|&(y, a, b)| o.set(y, i[a].or(i[b]).not(), 1)),
        7408 => QUAD.iter().for_each(|&(y, a, b)| o.set(y, i[a].and(i[b]), 1)),
        7432 => QUAD.iter().for_each(|&(y, a, b)| o.set(y, i[a].or(i[b]), 1)),
        7436 => QUAD.iter().for_each(|&(y, a, b)| o.set(y, i[a].or(i[b]).not(), 1)),
        7438 => QUAD.iter().for_each(|&(y, a, b)| o.set(y, if i[a] == T && i[b] == T { F } else { U }, 1)),
        7486 => QUAD.iter().for_each(|&(y, a, b)| o.set(y, i[a].xor(i[b]), 1)),
        747266 => QUAD.iter().for_each(|&(y, a, b)| o.set(y, i[a].xor(i[b]).not(), 1)),
        74266 => {
            for (y, a, b) in QUAD_266 {
                o.set(y, if i[a].xor(i[b]).not() == T { U } else { F }, 1);
            }
        }
        74125 => {
            for (y, enable, a) in [(2, 0, 1), (5, 3, 4), (6, 8, 7), (9, 11, 10)] {
                o.set(y, if i[enable] == T { U } else { i[a] }, 1);
            }
        }
        7404 | 7414 | 7419 => HEX.iter().for_each(|&(y, a)| o.set(y, i[a].not(), 1)),
        7434 => HEX.iter().for_each(|&(y, a)| o.set(y, i[a], 1)),
        7405 => {
            for (y, a) in HEX {
                o.set(
                    y,
                    if i[a] == T {
                        F
                    } else if i[a] == F {
                        U
                    } else {
                        E
                    },
                    1,
                );
            }
        }
        7410 | 7411 | 7427 => {
            for (y, ports) in [(5, [2, 3, 4]), (10, [0, 1, 11]), (6, [7, 8, 9])] {
                let v = match chip.id {
                    7410 => all(i, &ports).not(),
                    7411 => all(i, &ports),
                    _ => any(i, &ports).not(),
                };
                o.set(y, v, 2);
            }
        }
        744075 => {
            for (y, ports) in [(5, [2, 3, 4]), (7, [0, 1, 6]), (8, [9, 10, 11])] {
                o.set(y, any(i, &ports), 1);
            }
        }
        7413 | 7418 | 7420 | 7421 => {
            for (y, ports, delay) in [(4, [0, 1, 2, 3], 3), (5, [6, 7, 8, 9], 4)] {
                let v = all(i, &ports);
                o.set(y, if chip.id == 7421 { v } else { v.not() }, delay);
            }
        }
        7430 => o.set(6, all(i, &[0, 1, 2, 3, 4, 5, 7, 8]).not(), 1),
        7451 => {
            o.set(5, all(i, &[1, 2]).or(all(i, &[3, 4])).not(), 3);
            o.set(6, all(i, &[0, 9]).or(all(i, &[7, 8])).not(), 3);
        }
        7454 => {
            let v = all(i, &[0, 8]).or(all(i, &[1, 2])).or(all(i, &[3, 4])).or(all(i, &[6, 7]));
            o.set(5, v.not(), 3);
        }
        7458 => {
            o.set(5, all(i, &[1, 2]).or(all(i, &[3, 4])), 5);
            o.set(6, all(i, &[0, 11, 10]).or(all(i, &[9, 8, 7])), 5);
        }
        7464 => {
            let v = all(i, &[1, 2]).or(all(i, &[3, 4, 5])).or(all(i, &[7, 8])).or(all(i, &[9, 10, 11, 0]));
            o.set(6, v.not(), 7);
        }
        7487 => {
            let (b, c) = (i[5], i[0]);
            for (y, a) in [(2, 1), (4, 3), (6, 7), (8, 9)] {
                let v = if b == T {
                    c.not()
                } else if b != F {
                    E
                } else if c == T {
                    i[a]
                } else if c == F {
                    i[a].not()
                } else {
                    E
                };
                o.set(y, v, 1);
            }
        }

        // Decoders, encoders, selectors
        7442..=7444 => {
            let inputs = [13, 12, 11, 10];
            let bad = inputs.iter().any(|&k| i[k].is_error() || i[k].is_unknown());
            let code = number(i, &inputs);
            for y in 0..10 {
                let chosen = match chip.id {
                    7442 => code == y as i64,
                    7443 => code == y as i64 + 3,
                    _ => code == [2, 6, 7, 5, 4, 12, 13, 15, 14, 10][y],
                };
                o.set(y, if bad { U } else { Value::bit(!chosen) }, 1);
            }
        }
        7447 => {
            let (lamp_test, blank, blank_zero) = (i[2], i[3], i[4]);
            let inputs = [6, 0, 1, 5];
            let code = if inputs.iter().any(|&k| i[k] == U) { None } else { Some(number(i, &inputs) as usize) };
            let is_blank_zero = blank_zero == F && code == Some(0);
            let shown = if blank == F {
                Some(15)
            } else if lamp_test == F {
                Some(8)
            } else if is_blank_zero {
                Some(15)
            } else {
                code
            };
            for (k, y) in [11, 10, 9, 8, 7, 13, 12].into_iter().enumerate() {
                o.set(y, shown.map_or(U, |s| Value::bit(SEGMENTS[s] >> k & 1 == 0)), 3);
            }
            o.set(3, if is_blank_zero && lamp_test != F { F } else { U }, 3);
        }
        74138 => {
            let on = high(6) && low(4) && low(5);
            let code = number(i, &[0, 1, 2]);
            for (k, pin) in [15, 14, 13, 12, 11, 10, 9, 7].into_iter().enumerate() {
                o.set(p(pin), Value::bit(!(on && code == k as i64)), 1);
            }
        }
        74139 => {
            for (enable, a, b, outputs) in [(1, 2, 3, [4, 5, 6, 7]), (15, 14, 13, [12, 11, 10, 9])] {
                let code = number(i, &[p(a), p(b)]);
                for (k, pin) in outputs.into_iter().enumerate() {
                    o.set(p(pin), Value::bit(!(low(enable) && code == k as i64)), 1);
                }
            }
        }
        74148 => {
            let on = low(5);
            let code = if on { [10, 11, 12, 13, 1, 2, 3, 4].iter().rposition(|&pin| low(pin)) } else { None };
            for (k, pin) in [9, 7, 6].into_iter().enumerate() {
                o.set(p(pin), Value::bit(!matches!(code, Some(c) if c >> k & 1 != 0)), 1);
            }
            o.set(p(14), Value::bit(code.is_none()), 1);
            o.set(p(15), Value::bit(!(on && code.is_none())), 1);
        }
        74151 => {
            let data = [4, 3, 2, 1, 15, 14, 13, 12][number(i, &[p(11), p(10), p(9)]) as usize];
            let v = !high(7) && high(data);
            o.set(p(5), Value::bit(v), 1);
            o.set(p(6), Value::bit(!v), 1);
        }
        74153 => {
            let k = number(i, &[p(14), p(2)]) as usize;
            o.set(p(7), Value::bit(!high(1) && high([6, 5, 4, 3][k])), 1);
            o.set(p(9), Value::bit(!high(15) && high([10, 11, 12, 13][k])), 1);
        }
        74157 | 74158 => {
            for (a, b, y) in [(2, 3, 4), (5, 6, 7), (11, 10, 9), (14, 13, 12)] {
                let v = !high(15) && high(if high(1) { b } else { a });
                o.set(p(y), Value::bit(v != (chip.id == 74158)), 1);
            }
        }
        74257 => {
            let (off, select) = (i[p(15)], i[p(1)]);
            for (a, b, y) in [(2, 3, 4), (5, 6, 7), (11, 10, 9), (14, 13, 12)] {
                let (a, b) = (i[p(a)], i[p(b)]);
                let v = if select == T {
                    b
                } else if select == F || a == b {
                    a
                } else if [select, a, b].contains(&E) {
                    E
                } else {
                    U
                };
                let v = if off == F {
                    v
                } else if off == T || (v == U && off == U) {
                    U
                } else if off == E || v == E {
                    E
                } else {
                    U
                };
                o.set(p(y), v, 1);
            }
        }

        // Arithmetic
        7485 => {
            let (a, b) = (number(i, &[8, 10, 11, 13]), number(i, &[7, 9, 12, 0]));
            let (less, equal, more) = (i[1] == T, i[2] == T, i[3] == T);
            let (gt, eq, lt) = if a != b {
                (a > b, false, a < b)
            } else if equal {
                (false, true, false)
            } else {
                (!less, false, !more)
            };
            for (y, v) in [(4, gt), (5, eq), (6, lt)] {
                o.set(y, Value::bit(v), 1);
            }
        }
        74181 => {
            let group = |pins: [usize; 4]| number(i, &pins.map(p)) as u32;
            let (a, b, s) = (group([2, 23, 21, 19]), group([1, 22, 20, 18]), group([6, 5, 4, 3]));
            let first = a | b << 4 | (!b & 15) << 8 | s << 12;
            let x = pal4(first, &[(0x0011, 0x8000), (0x0101, 0x4000)]);
            let y = pal4(first, &[(0x0100, 0x2000), (0x0010, 0x1000), (0x0001, 0)]);
            let second = x | y << 4 | u32::from(!high(8)) << 8 | u32::from(high(7)) << 9;
            let z = [
                pal(second, &[0x300]),
                pal(second, &[0x301, 0x110]),
                pal(second, &[0x303, 0x112, 0x120]),
                pal(second, &[0x307, 0x116, 0x124, 0x140]),
            ];
            let g = pal(second, &[0x80, 0x48, 0x2c, 0x1e]);
            o.set(p(15), Value::bit(pal(second, &[0x0f])), 1);
            o.set(p(17), Value::bit(g), 1);
            o.set(p(16), Value::bit(!pal(second, &[0x20f]) || !g), 1);
            let f = [0, 1, 2, 3].map(|k| ((x ^ y) >> k & 1 != 0) != z[k]);
            o.set(p(14), if f == [true; 4] { U } else { F }, 1);
            for (k, pin) in [9, 10, 11, 13].into_iter().enumerate() {
                o.set(p(pin), Value::bit(f[k]), 1);
            }
        }
        74381 => {
            let group = |pins: [usize; 4]| number(i, &pins.map(p)) as u32;
            let (a, b) = (group([3, 1, 19, 17]), group([4, 2, 18, 16]));
            let (s0, s1, s2) = (high(5), high(6), high(7));
            let modes = [(s0 && s1) || !s2, !(s0 && s1) || s2, s0 || !s1, s1 || s2, s0 || s1];
            let modes = modes.iter().enumerate().fold(0, |m, (k, &v)| m | u32::from(v) << k);
            let first = a | (!a & 15) << 4 | b << 8 | (!b & 15) << 12 | modes << 16;
            let j = pal4(first, &[(0x1010, 0xc0000), (0x1001, 0x160000), (0x0110, 0xa0000)]);
            let k = pal4(first, &[(0x1010, 0x130000), (0x1001, 0xc0000), (0x0110, 0xc0000), (0x0101, 0x120000)]);
            let second = j | k << 4 | u32::from(!s2 && (s0 || s1)) << 8 | u32::from(high(15)) << 9;
            let l = [
                pal(second, &[0x300]),
                pal(second, &[0x301, 0x111]),
                pal(second, &[0x303, 0x113, 0x122]),
                pal(second, &[0x307, 0x117, 0x126, 0x144]),
            ];
            o.set(p(14), Value::bit(pal(second, &[0x0f])), 1);
            o.set(p(13), Value::bit(pal(second, &[0x88, 0x4c, 0x2e, 0x1f])), 1);
            for (n, pin) in [8, 9, 11, 12].into_iter().enumerate() {
                o.set(p(pin), Value::bit((k >> n & 1 != 0) != l[n]), 1);
            }
        }
        74182 => {
            let q = [4, 2, 15, 6].map(|pin| !high(pin));
            let g = [3, 1, 14, 5].map(|pin| !high(pin));
            let mut carry = [high(13); 5];
            let mut group = false;
            for k in 0..4 {
                carry[k + 1] = g[k] || (q[k] && carry[k]);
                group = g[k] || (q[k] && group);
            }
            o.set(p(7), Value::bit(q != [true; 4]), 1);
            o.set(p(10), Value::bit(!group), 1);
            for (k, pin) in [(1, 12), (2, 11), (3, 9)] {
                o.set(p(pin), Value::bit(carry[k]), 1);
            }
        }
        74283 => {
            let sum = number(i, &[4, 2, 12, 10]) + number(i, &[5, 1, 13, 9]) + number(i, &[6]);
            for (k, y) in [3, 0, 11, 8, 7].into_iter().enumerate() {
                o.set(y, Value::bit(sum >> k & 1 != 0), 1);
            }
        }
        74688 => {
            let pairs = [(2, 3), (4, 5), (6, 7), (8, 9), (11, 12), (13, 14), (15, 16), (17, 18)];
            let same = pairs.iter().all(|&(a, b)| i[p(a)].is_fully_defined() && i[p(a)] == i[p(b)]);
            o.set(p(19), Value::bit(!(low(1) && same)), 1);
        }

        // Bus drivers
        74240 | 74241 | 74244 => {
            let v = |k: usize| if chip.id == 74240 { i[k].not() } else { i[k] };
            let second_off = if chip.id == 74241 { F } else { T };
            for (y, a) in [(16, 1), (14, 3), (12, 5), (10, 7)] {
                o.set(y, if i[0] == T { U } else { v(a) }, 1);
            }
            for (y, a) in [(8, 9), (6, 11), (4, 13), (2, 15)] {
                o.set(y, if i[17] == second_off { U } else { v(a) }, 1);
            }
        }
        74245 => {
            for port in 1..=16 {
                let driven = i[17] != T && (i[0] == T) == (port > 8);
                o.set(port, if driven { i[17 - port] } else { U }, 1);
            }
        }
        74640 => {
            for port in 1..=16 {
                let driven = i[17] == F && i[0] == if port > 8 { T } else { F };
                o.set(port, if driven { i[17 - port].not() } else { U }, 1);
            }
        }
        74365 => {
            let on = low(1) && low(15);
            for (a, y) in [(2, 3), (4, 5), (6, 7), (10, 9), (12, 11), (14, 13)] {
                o.set(p(y), if on { i[p(a)] } else { U }, 1);
            }
        }
        74541 => {
            let on = low(1) && low(19);
            for a in 2..=9 {
                o.set(p(20 - a), if on { i[p(a)] } else { U }, 1);
            }
        }

        // Flip-flops, latches and registers
        7474 => {
            for (k, [clear, d, clock, preset, q, nq]) in
                [[0, 1, 2, 3, 4, 5], [11, 10, 9, 8, 7, 6]].into_iter().enumerate()
            {
                let rose = m.rose(k, i[clock]);
                match (i[clear] == F, i[preset] == F) {
                    (true, true) => m.bits[k] = U,
                    (true, false) => m.bits[k] = F,
                    (false, true) => m.bits[k] = T,
                    _ if rose => m.bits[k] = stored(i[d]),
                    _ => {}
                }
                o.set(q, m.bits[k], 8);
                o.set(nq, m.bits[k].not(), 8);
            }
        }
        7476 => {
            let halves = [[0, 1, 2, 3, 13, 12, 11], [4, 5, 6, 7, 10, 9, 8]];
            for (n, [clock, preset, clear, j, k, q, nq]) in halves.into_iter().enumerate() {
                let fell = m.fell(n, i[clock]);
                let b = &mut m.bits[n];
                match (i[preset] == F, i[clear] == F) {
                    (true, true) => *b = U,
                    (true, false) => *b = T,
                    (false, true) => *b = F,
                    _ if fell => match (i[j], i[k]) {
                        (T, T) => *b = b.not(),
                        (T, F) => *b = T,
                        (F, T) => *b = F,
                        _ => {}
                    },
                    _ => {}
                }
                o.set(q, m.bits[n], 8);
                o.set(nq, m.bits[n].not(), 8);
            }
        }
        74107 => {
            for (n, [clock, reset, j, k, q, nq]) in [[10, 11, 0, 3, 2, 1], [7, 8, 6, 9, 4, 5]].into_iter().enumerate() {
                let fell = m.fell(n, i[clock]);
                let reset = i[reset];
                if reset != T {
                    m.bits[n] = if reset == F || reset == E { reset } else { U };
                } else if fell {
                    m.bits[n] = jk(m.bits[n], i[j], i[k]);
                }
                o.set(q, m.bits[n], 8);
                o.set(nq, flip(m.bits[n]), 8);
            }
        }
        74175 => {
            let rose = m.rose(0, i[7]);
            for (k, [d, q, nq]) in [[3, 1, 2], [4, 6, 5], [10, 8, 9], [11, 13, 12]].into_iter().enumerate() {
                if i[0] == F {
                    m.bits[k] = F;
                } else if rose {
                    m.bits[k] = stored(i[d]);
                }
                o.set(q, m.bits[k], 8);
                o.set(nq, m.bits[k].not(), 8);
            }
        }
        74273 | 74377 | 74374 => {
            let rose = m.rose(0, i[9]);
            let load = rose && (chip.id != 74377 || i[0] == F);
            let ports = [(2, 1), (3, 4), (6, 5), (7, 8), (11, 10), (12, 13), (15, 14), (16, 17)];
            for (k, (d, q)) in ports.into_iter().enumerate() {
                if chip.id == 74273 && i[0] == F {
                    m.bits[k] = F;
                } else if load {
                    m.bits[k] = if chip.id == 74374 { i[d] } else { stored(i[d]) };
                }
                if chip.id == 74374 {
                    o.set(q, if i[0] == F { m.bits[k] } else { U }, 1);
                } else {
                    o.set(q, m.bits[k], 8);
                }
            }
        }
        74173 => {
            if high(15) {
                m.bits[..4].fill(F);
            } else if low(9) && low(10) && m.rose(0, i[p(7)]) {
                // The clock goes unnoticed while loading is off.
                for (k, pin) in [14, 13, 12, 11].into_iter().enumerate() {
                    m.bits[k] = i[p(pin)];
                }
            }
            let on = low(1) && low(2);
            for (k, pin) in [3, 4, 5, 6].into_iter().enumerate() {
                o.set(p(pin), if on { m.bits[k] } else { U }, 1);
            }
        }
        74259 => {
            let (reset, off) = (i[p(15)], i[p(14)]);
            if reset == F && off == T {
                m.bits[..8].fill(F);
            } else if off == F && (reset == F || reset == T) {
                let address = [1, 2, 3].map(|pin| i[p(pin)]);
                let certain = address.iter().all(|a| a.is_fully_defined());
                let d = i[p(13)];
                for k in 0..8 {
                    let idle = if reset == F { F } else { m.bits[k] };
                    let excluded = (0..3).any(|b| address[b] == Value::bit(k >> b & 1 == 0));
                    m.bits[k] = if excluded || d == idle {
                        idle
                    } else if certain {
                        d
                    } else if d == E || idle == E || (d.is_fully_defined() && idle.is_fully_defined()) {
                        E
                    } else {
                        U
                    };
                }
            }
            for (k, pin) in [4, 5, 6, 7, 9, 10, 11, 12].into_iter().enumerate() {
                o.set(p(pin), m.bits[k], 1);
            }
        }
        74670 => {
            let write = number(i, &[p(14), p(13)]);
            let read = number(i, &[p(5), p(4)]);
            if low(12) {
                for (k, pin) in [15, 1, 2, 3].into_iter().enumerate() {
                    m.bits[write as usize * 4 + k] = stored(i[p(pin)]);
                }
            }
            for (k, pin) in [10, 9, 7, 6].into_iter().enumerate() {
                o.set(p(pin), if low(11) { m.bits[read as usize * 4 + k] } else { U }, 1);
            }
        }

        // Counters
        7493 => {
            let (a, b) = (m.fell(0, i[7]), m.fell(1, i[0]));
            if i[1] == T && i[2] == T {
                m.bits[..4].fill(F);
            } else {
                if a {
                    m.bits[0] = m.bits[0].not();
                }
                if b {
                    let mut carry = T;
                    for bit in &mut m.bits[1..4] {
                        (*bit, carry) = (bit.xor(carry), bit.and(carry));
                    }
                }
            }
            for (k, y) in [6, 4, 3, 5].into_iter().enumerate() {
                o.set(y, m.bits[k], 4);
            }
        }
        74161 | 74163 => {
            let rose = m.rose(0, i[1]);
            let clear = i[0].to_u64() == 0;
            if clear && (chip.id == 74161 || rose) {
                m.store(0, 4, 0);
            } else if rose {
                if i[7].to_u64() == 0 {
                    m.store(0, 4, loose_number(i, &[2, 3, 4, 5]));
                } else if i[6].and(i[8]).to_u64() == 1 {
                    m.count(0, 4, 16);
                }
            }
            for (k, y) in [12, 11, 10, 9].into_iter().enumerate() {
                o.set(y, m.bits[k], 1);
            }
            o.set(13, m.bits[..4].iter().fold(i[8], |v, &b| v.and(b)), 1);
        }
        74190 => {
            const UP: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 9, 4, 9, 0, 9, 0];
            const DOWN: [u8; 16] = [9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 3, 4, 5, 6];
            let clock = i[p(14)];
            let rose = m.rose(0, clock);
            let (enable, down) = (i[p(4)], i[p(5)]);
            let d = [15, 1, 10, 9].map(|pin| i[p(pin)]);
            let b = &mut m.bits;
            let sources = [i[p(11)], enable, down, d[0], d[1], d[2], d[3], b[0], b[1], b[2], b[3]];
            let count = agree(&sources, 4, |s| {
                let now = s >> 7;
                if s & 1 == 0 {
                    s >> 3 & 15
                } else if rose && s & 2 == 0 {
                    (if s & 4 != 0 { DOWN } else { UP })[now as usize] as u32
                } else {
                    now
                }
            });
            b[..4].copy_from_slice(&count);
            let sources = [enable, down, clock, count[0], count[1], count[2], count[3]];
            let flags = agree(&sources, 2, |s| {
                let code = s >> 3;
                let terminal = if s & 2 != 0 { code == 0 } else { code & 9 == 9 };
                let ripple = !(terminal && s & 1 == 0 && s & 4 == 0);
                u32::from(terminal) | u32::from(ripple) << 1
            });
            for (k, pin) in [3, 2, 6, 7].into_iter().enumerate() {
                o.set(p(pin), count[k], 1);
            }
            o.set(p(12), flags[0], 1);
            o.set(p(13), flags[1], 1);
        }
        74192 | 74193 => {
            let max = if chip.id == 74192 { 9 } else { 15 };
            let (down, up) = (i[3], i[4]);
            let [down_was, up_was, ..] = std::mem::replace(&mut m.clocks, [down, up, F, F]);
            let mut n = m.number(4);
            let (mut carry, mut borrow) = (T, T);
            let (down_stays, up_stays) = (down_was == T && down == T, up_was == T && up == T);
            if i[12] == T {
                n = 0;
            } else if i[9] == F {
                n = loose_number(i, &[13, 0, 8, 7]);
                if n > max {
                    n = 0;
                }
            } else if down_was == F && down == T && up_stays {
                n = if n == 0 { max } else { n - 1 };
            } else if up_was == F && up == T && down_stays {
                n = if n >= max { 0 } else { n + 1 };
            } else if up_was == T && up == F && down_stays {
                carry = Value::bit(n != max);
            } else if down_was == T && down == F && up_stays {
                borrow = Value::bit(n != 0);
            } else {
                (carry, borrow) = (m.bits[4], m.bits[5]);
            }
            m.store(0, 4, n);
            (m.bits[4], m.bits[5]) = (carry, borrow);
            for (k, y) in [2, 1, 5, 6, 10, 11].into_iter().enumerate() {
                o.set(y, m.bits[k], 4);
            }
        }
        74390 => {
            for (n, [cp0, cp1, reset, q0, q1, q2, q3]) in
                [[0, 3, 1, 2, 4, 5, 6], [13, 10, 12, 11, 9, 8, 7]].into_iter().enumerate()
            {
                let (two, five) = (m.fell(n * 2, i[cp0]), m.fell(n * 2 + 1, i[cp1]));
                let b = &mut m.bits[n * 4..n * 4 + 4];
                if i[reset] == T {
                    b.fill(F);
                } else {
                    if two {
                        b[0] = flip(b[0]);
                    }
                    if five {
                        let (b1, b2, b3) = (b[1], b[2], b[3]);
                        b[1] = if b3 == F { flip(b1) } else { F };
                        b[2] = if b1 == T { flip(b2) } else { b2 };
                        b[3] = if b1 == T && b2 == T { flip(b3) } else { F };
                    }
                }
                for (k, y) in [q0, q1, q2, q3].into_iter().enumerate() {
                    o.set(y, b[k], 4);
                }
            }
        }
        74393 => {
            for (n, [clock, reset, q0, q1, q2, q3]) in
                [[0, 1, 2, 3, 4, 5], [11, 10, 9, 8, 7, 6]].into_iter().enumerate()
            {
                let fell = m.fell(n, i[clock]);
                if i[reset] == T {
                    m.store(n * 4, 4, 0);
                } else if fell {
                    m.count(n * 4, 4, 16);
                }
                for (k, y) in [q0, q1, q2, q3].into_iter().enumerate() {
                    o.set(y, m.bits[n * 4 + k], 4);
                }
            }
        }
        744017 => {
            let (cp0, cp1) = (i[12], i[11]);
            let (rose, fell) = (m.rose(0, cp0), m.fell(1, cp1));
            if i[13] == T {
                m.store(0, 4, 0);
            } else if (rose && cp1 == F) || (fell && cp0 == T) {
                m.count(0, 4, 10);
            }
            let step = m.number(4);
            for (k, y) in [2, 1, 3, 6, 8, 0, 4, 5, 7, 9].into_iter().enumerate() {
                o.set(y, Value::bit(k as i64 == step), 4);
            }
            o.set(10, Value::bit(step < 5), 4);
        }
        744060 => {
            let fell = m.fell(0, i[7]);
            if i[8] == T {
                m.store(0, 14, 0);
            } else if fell {
                m.count(0, 14, 1 << 14);
            }
            for (y, k) in [(0, 11), (1, 12), (2, 13), (3, 5), (4, 4), (5, 6), (6, 3), (9, 8), (10, 7), (11, 9)] {
                o.set(y, m.bits[k], 4);
            }
        }

        // Shift registers
        74164 => {
            let rose = m.rose(0, i[6]);
            let outputs = [2, 3, 4, 5, 8, 9, 10, 11];
            if i[7] == F {
                m.bits[..8].fill(F);
            } else if rose {
                // Shifts what is on the output pins, not what is stored.
                for k in 1..8 {
                    m.bits[k] = i[outputs[k - 1]];
                }
                m.bits[0] = Value::bit(i[0] == T && i[1] == T);
            }
            for (k, y) in outputs.into_iter().enumerate() {
                o.set(y, m.bits[k], 4);
            }
        }
        74165 => {
            let rose = m.rose(0, i[1]);
            if i[0] == F {
                for (k, d) in [5, 4, 3, 2, 12, 11, 10, 9].into_iter().enumerate() {
                    m.bits[k] = i[d];
                }
            } else if rose && i[13] == F {
                m.shift_down(8, i[8]);
            }
            o.set(6, m.bits[0].not(), 4);
            o.set(7, m.bits[0], 4);
        }
        74166 => {
            let rose = m.rose(0, i[6]);
            if i[7] == F {
                m.bits[..8].fill(F);
            } else if rose && i[5] != T {
                if i[13] == F {
                    for (k, d) in [12, 10, 9, 8, 4, 3, 2, 1].into_iter().enumerate() {
                        m.bits[k] = i[d];
                    }
                } else if i[13] == T {
                    m.shift_down(8, i[0]);
                }
            }
            o.set(11, m.bits[0], 4);
        }
        74194 | 74299 => {
            let wide = chip.id == 74299;
            // clear, clock, mode, shift right input, shift left input
            let [clear, clock, s0, s1, right, left] = if wide { [9, 12, 1, 19, 11, 18] } else { [1, 11, 9, 10, 2, 7] };
            let data: &[usize] = if wide { &[16, 4, 15, 5, 14, 6, 13, 7] } else { &[6, 5, 4, 3] };
            let len = data.len();
            if low(clear) {
                m.bits[..len].fill(F);
            } else if m.rose(0, i[p(clock)]) {
                match (high(s1), high(s0)) {
                    (true, true) => {
                        for (k, &pin) in data.iter().enumerate() {
                            m.bits[k] = i[p(pin)];
                        }
                    }
                    (true, false) => m.shift_up(len, i[p(left)]),
                    (false, true) => m.shift_down(len, i[p(right)]),
                    _ => {}
                }
            }
            if wide {
                let on = low(2) && low(3) && (low(1) || low(19));
                o.set(p(8), m.bits[7], 1);
                o.set(p(17), m.bits[0], 1);
                for (k, &pin) in data.iter().enumerate() {
                    o.set(p(pin), if on { m.bits[k] } else { U }, 1);
                }
            } else {
                for (k, pin) in [12, 13, 14, 15].into_iter().enumerate() {
                    o.set(p(pin), m.bits[k], 1);
                }
            }
        }
        74594 | 74595 => {
            // Bits 0 to 7 shift, 8 to 15 hold the outputs.
            let (shift, store) = (m.rose(0, i[p(11)]), m.rose(1, i[p(12)]));
            if store {
                m.bits.copy_within(0..8, 8);
            }
            if low(10) {
                m.bits[..8].fill(F);
                if store {
                    m.bits[8..16].fill(F);
                }
            } else if shift {
                m.shift_up(8, i[p(14)]);
            }
            if chip.id == 74594 && low(13) {
                m.bits[8..16].fill(F);
            }
            let on = chip.id == 74594 || low(13);
            for (k, pin) in [15, 1, 2, 3, 4, 5, 6, 7].into_iter().enumerate() {
                o.set(p(pin), if on { m.bits[8 + k] } else { U }, 1);
            }
            o.set(p(9), m.bits[7], 1);
        }
        744094 => {
            // Bits 0 to 7 shift, 8 to 15 hold the outputs, 16 is QS2.
            let (rose, fell) = m.edge(0, i[p(3)]);
            if rose {
                m.shift_up(8, i[p(2)]);
            }
            if fell {
                m.bits[16] = m.bits[7];
            }
            if high(1) {
                m.bits.copy_within(0..8, 8);
            }
            for (k, pin) in [4, 5, 6, 7, 14, 13, 12, 11].into_iter().enumerate() {
                o.set(p(pin), if high(15) { m.bits[8 + k] } else { U }, 1);
            }
            o.set(p(9), m.bits[7], 1);
            o.set(p(10), m.bits[16], 1);
        }
        id => unreachable!("no behaviour for {id}"),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_chip_drives_its_outputs() {
        for c in CHIPS {
            for level in [Value::default(), F, T, U, E] {
                let out = eval(c, true, &mut Mem::new(c), &[level; MAX_PORTS]);
                let mut ports: Vec<_> = out.iter().map(|o| o.0).collect();
                ports.sort();
                ports.dedup();
                assert_eq!(ports.len(), out.len, "{} sets a port twice", c.id);
                assert_eq!(ports.len(), c.outputs.len() + c.inouts.len(), "{}", c.id);
                assert!(out.iter().all(|o| o.2 <= MAX_DELAY));
            }
        }
    }
}
