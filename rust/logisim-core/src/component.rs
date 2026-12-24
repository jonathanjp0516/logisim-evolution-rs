//! Built-in components: attribute parsing, port geometry and simulation
//! parameters. Behaviour lives in [`crate::sim`].

use crate::circ::{Attrs, Project, RawComp, Version};
use crate::geom::{loc, Facing, Loc};
use crate::ttl::{self, Chip};
use crate::value::Value;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    In,
    Out,
    InOut,
}

/// A connection point relative to the component's location.
/// Width 0 means "whatever it is connected to".
#[derive(Clone, Copy, Debug)]
pub struct Port {
    pub at: Loc,
    pub dir: Dir,
    pub width: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GateOp {
    And,
    Or,
    Xor,
    /// "exactly one input is 1"
    One,
}

/// What an output does with bits it does not drive actively.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OutMode {
    Both,
    /// 0 / floating
    LowOnly,
    /// floating / 1
    HighOnly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    Rising,
    Falling,
    High,
    Low,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlipFlop {
    D,
    T,
    JK,
    SR,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shift {
    LogicalLeft,
    LogicalRight,
    ArithmeticRight,
    RollLeft,
    RollRight,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    Wrap,
    Stay,
    Continue,
    Load,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pull {
    None,
    Up,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extend {
    Zero,
    One,
    Sign,
    Input,
}

/// Port indices and options of a RAM. Port order: address, data outputs, data
/// inputs, then the control ports.
#[derive(Clone, Debug)]
pub struct RamCfg {
    pub addr_bits: u32,
    pub width: u32,
    pub line_enables: bool,
    pub trigger: Trigger,
    pub async_read: bool,
    pub read_after_write: bool,
    pub separate: bool,
    pub controlled: bool,
    pub misaligned: bool,
    pub lines: usize,
    pub data_out: usize,
    pub data_in: usize,
    pub oe: Option<usize>,
    pub we: usize,
    pub clk: Option<usize>,
    pub le: usize,
    pub be: usize,
    pub n_be: usize,
    pub clr: Option<usize>,
}

#[derive(Debug)]
pub struct RomCfg {
    pub addr_bits: u32,
    pub width: u32,
    pub lines: usize,
    pub misaligned: bool,
    pub words: Vec<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct ClockCfg {
    pub high: i32,
    pub low: i32,
    pub phase: i32,
}

#[derive(Clone, Debug)]
pub struct Splitter {
    /// For each bit of the combined end: which split end (0 = none) and which
    /// bit within that end.
    pub bits: Vec<(u32, u32)>,
}

#[derive(Clone, Debug)]
pub enum Kind {
    /// Takes part in connectivity only.
    Inert,
    Splitter(Rc<Splitter>),
    Tunnel(String),
    PullResistor(Value),
    Pin {
        output: bool,
        pull: Pull,
        tristate: bool,
        width: u32,
    },
    Subcircuit(usize),
    Clock(ClockCfg),
    /// Drives the same value forever.
    Drive(Value),

    Gate {
        op: GateOp,
        invert: bool,
        negated: u64,
        out: OutMode,
        width: u32,
    },
    /// NOT gate (invert) or buffer.
    /// `strict`: undefined inputs give errors (project option).
    Buffer {
        invert: bool,
        out: OutMode,
        width: u32,
        strict: bool,
    },
    Controlled {
        invert: bool,
        width: u32,
        strict: bool,
    },
    Transistor {
        p_type: bool,
        width: u32,
    },
    TransmissionGate {
        width: u32,
    },
    BitExtender {
        out: u32,
        ext: Extend,
    },

    Mux {
        sel: u32,
        enable: bool,
        disabled_zero: bool,
        width: u32,
    },
    /// Demultiplexer, or decoder when `data` is false.
    Demux {
        sel: u32,
        enable: bool,
        disabled_zero: bool,
        tristate: bool,
        width: u32,
        data: bool,
    },
    PriorityEncoder {
        sel: u32,
        disabled_zero: bool,
    },
    BitSelector {
        group: u32,
    },

    Adder {
        width: u32,
    },
    Subtractor {
        width: u32,
    },
    Multiplier {
        width: u32,
        unsigned_a: bool,
        unsigned_b: bool,
    },
    Divider {
        width: u32,
        unsigned: bool,
    },
    Negator {
        width: u32,
    },
    Absolute {
        width: u32,
    },
    MinMax {
        width: u32,
        unsigned: bool,
    },
    Comparator {
        width: u32,
        unsigned: bool,
    },
    Shifter {
        width: u32,
        shift: Shift,
    },
    BitAdder {
        inputs: u32,
        out: u32,
    },
    BitFinder {
        high: bool,
        want: bool,
        out: u32,
    },

    FlipFlop {
        kind: FlipFlop,
        trigger: Trigger,
    },
    Register {
        width: u32,
        trigger: Trigger,
    },
    Counter {
        width: u32,
        trigger: Trigger,
        max: u64,
        goal: Goal,
    },
    ShiftRegister {
        width: u32,
        trigger: Trigger,
        len: u32,
        parallel: bool,
        taps: u32,
    },
    Random {
        width: u32,
        trigger: Trigger,
        seed: u32,
    },
    Ram(Rc<RamCfg>),
    Rom(Rc<RomCfg>),
    /// `power`: has supply pins and only works with proper levels on them.
    Ttl {
        chip: &'static Chip,
        power: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Component {
    pub name: String,
    pub label: String,
    pub loc: Loc,
    pub facing: Facing,
    pub kind: Kind,
    pub ports: Vec<Port>,
}

impl Component {
    pub fn port_loc(&self, i: usize) -> Loc {
        let p = self.ports[i].at;
        Loc::snapped(self.loc.x + p.x, self.loc.y + p.y)
    }
}

/// Typed access to the attributes of one component. A missing or malformed
/// attribute yields the default, like in the original.
struct Get<'a>(&'a Attrs);

fn parse_radix(s: &str) -> Option<u64> {
    let raw = s.to_lowercase();
    let (neg, body) = match raw.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, &raw[..]),
    };
    let (digits, radix) = if let Some(h) = body.strip_prefix("0x") {
        (h, 16)
    } else if let Some(b) = body.strip_prefix("0b") {
        (b, 2)
    } else if body.len() > 1 && body.starts_with('0') {
        (&body[1..], 8)
    } else {
        (body, 10)
    };
    let v = u64::from_str_radix(digits, radix).ok()?;
    Some(if neg { v.wrapping_neg() } else { v })
}

impl<'a> Get<'a> {
    fn raw(&self, k: &str) -> Option<&'a str> {
        self.0.get(k).map(String::as_str)
    }
    fn int(&self, k: &str, default: i64, lo: i64, hi: i64) -> i64 {
        self.raw(k).and_then(|v| v.parse().ok()).filter(|v| (lo..=hi).contains(v)).unwrap_or(default)
    }
    fn bits(&self, k: &str, default: u32) -> u32 {
        self.bits_in(k, default, 1, 64)
    }
    fn bits_in(&self, k: &str, default: u32, lo: i64, hi: i64) -> u32 {
        let v = self.raw(k).map(|v| v.strip_prefix('/').unwrap_or(v));
        v.and_then(|v| v.parse().ok()).filter(|v| (lo..=hi).contains(v)).map_or(default, |v: i64| v as u32)
    }
    fn hex(&self, k: &str, default: u64) -> u64 {
        self.raw(k).and_then(parse_radix).unwrap_or(default)
    }
    fn flag(&self, k: &str, default: bool) -> bool {
        self.raw(k).map_or(default, |v| v.eq_ignore_ascii_case("true"))
    }
    /// The value for the matching option, or for the first one.
    fn one_of<T: Copy>(&self, k: &str, options: &[(&str, T)]) -> T {
        let v = self.raw(k);
        options.iter().find(|o| Some(o.0) == v).unwrap_or(&options[0]).1
    }
    fn facing(&self, default: Facing) -> Facing {
        self.raw("facing").and_then(Facing::parse).unwrap_or(default)
    }
    fn trigger(&self, levels: bool) -> Trigger {
        use Trigger::*;
        let all = [("rising", Rising), ("falling", Falling), ("high", High), ("low", Low)];
        self.one_of("trigger", if levels { &all } else { &all[..2] })
    }
    fn classic(&self) -> bool {
        self.raw("appearance") == Some("classic")
    }
    fn out_mode(&self) -> OutMode {
        self.one_of("out", &[("01", OutMode::Both), ("0Z", OutMode::LowOnly), ("Z1", OutMode::HighOnly)])
    }
}

fn port(dir: Dir, x: i32, y: i32, width: u32) -> Port {
    Port { at: loc(x, y), dir, width }
}
fn input(x: i32, y: i32, width: u32) -> Port {
    port(Dir::In, x, y, width)
}
fn output(x: i32, y: i32, width: u32) -> Port {
    port(Dir::Out, x, y, width)
}
fn at(dir: Dir, l: Loc, width: u32) -> Port {
    Port { at: Loc::snapped(l.x, l.y), dir, width }
}

type Built = (Kind, Vec<Port>);

/// A chip with two rows of pins.
fn dip(a: &Get, chip: &'static Chip) -> Built {
    let power = a.flag("VccGndPorts", false);
    let facing = a.facing(Facing::East);
    let half = chip.pins as i32 / 2;
    let place = |pin: u8| {
        let k = pin as i32 - 1;
        // For a chip that faces east: along the row, and across.
        let (x, y) = if k < half { (k * 20 + 10, chip.height - 30) } else { ((2 * half - k) * 20 - 10, -30) };
        match facing {
            Facing::East => (x, y),
            Facing::West => (-x, -y),
            Facing::North => (y, -x),
            Facing::South => (-y, x),
        }
    };
    let mut ports = vec![];
    for pin in (1..=chip.pins).filter(|p| *p != chip.vcc && *p != chip.gnd && !chip.unused.contains(p)) {
        let dir = if chip.outputs.contains(&pin) {
            Dir::Out
        } else if chip.inouts.contains(&pin) {
            Dir::InOut
        } else {
            Dir::In
        };
        let (x, y) = place(pin);
        ports.push(port(dir, x, y, 1));
    }
    if power {
        for pin in [chip.gnd, chip.vcc] {
            let (x, y) = place(pin);
            ports.push(input(x, y, 1));
        }
    }
    (Kind::Ttl { chip, power }, ports)
}

/// Builds a component from its description in the file.
pub fn build(raw: &RawComp, prj: &Project) -> Result<Component, String> {
    let a = Get(&raw.attrs);
    let ver = prj.version;
    let (kind, ports) = match &raw.lib {
        None => {
            let Some(c) = prj.circuits.iter().position(|c| c.name == raw.name) else {
                return Err(format!("no circuit or component named '{}'", raw.name));
            };
            // Ports depend on the other circuit; filled in by the caller.
            (Kind::Subcircuit(c), vec![])
        }
        Some(lib) if !lib.starts_with('#') => {
            return Err(format!("'{}' comes from external library {lib}, which is not supported", raw.name));
        }
        Some(_) => builtin(&raw.name, &a, ver, prj)?,
    };
    Ok(Component {
        name: raw.name.clone(),
        label: a.raw("label").unwrap_or("").to_string(),
        loc: raw.loc,
        facing: a.facing(Facing::East),
        kind,
        ports,
    })
}

fn builtin(name: &str, a: &Get, ver: Version, prj: &Project) -> Result<Built, String> {
    let w1 = a.bits("width", 1);
    let w8 = a.bits("width", 8);
    let strict = prj.gate_undefined_error;
    // Data ports shared by the two-operand arithmetic components.
    let in0 = input(-40, -10, w8);
    let in1 = input(-40, 10, w8);
    let unsigned = || a.one_of("mode", &[("unsigned", true), ("twosComplement", false)]);
    let gate = |op, invert, bonus| gate(a, op, invert, bonus);
    use GateOp::*;
    Ok(match name {
        // ----- wiring -----
        "Splitter" => splitter(a, ver),
        "Pin" => pin(a),
        "Probe" => (Kind::Inert, vec![input(0, 0, 0)]),
        "Tunnel" => (Kind::Tunnel(a.raw("label").unwrap_or("").trim().to_string()), vec![port(Dir::InOut, 0, 0, w1)]),
        "Pull Resistor" => (
            Kind::PullResistor(a.one_of("pull", &[("0", Value::FALSE), ("1", Value::TRUE), ("X", Value::ERROR)])),
            vec![port(Dir::InOut, 0, 0, 0)],
        ),
        "Clock" => (
            Kind::Clock(ClockCfg {
                high: a.int("highDuration", 1, 1, i32::MAX as i64) as i32,
                low: a.int("lowDuration", 1, 1, i32::MAX as i64) as i32,
                phase: a.int("phaseOffset", 0, 0, i32::MAX as i64) as i32,
            }),
            vec![output(0, 0, 1)],
        ),
        "Constant" => (Kind::Drive(Value::known(w1, a.hex("value", 1))), vec![output(0, 0, w1)]),
        "Ground" => (Kind::Drive(Value::known(w1, 0)), vec![output(0, 0, w1)]),
        "Power" => (Kind::Drive(Value::known(w1, u64::MAX)), vec![output(0, 0, w1)]),
        // The original pulses for a wall-clock time; headless runs see the start value.
        "POR" => {
            let start_high = a.raw("porTransition") != Some("2");
            (Kind::Drive(Value::bit(start_high)), vec![output(0, 0, 1)])
        }
        "NoConnect" => (Kind::Inert, vec![port(Dir::InOut, 0, 0, w1)]),
        "Bit Extender" => {
            let (i, o) = (a.bits("in_width", 8), a.bits("out_width", 16));
            let ext = a.one_of(
                "type",
                &[("sign", Extend::Sign), ("zero", Extend::Zero), ("one", Extend::One), ("input", Extend::Input)],
            );
            let mut p = vec![output(0, 0, o), input(-40, 0, i)];
            if ext == Extend::Input {
                p.push(input(-20, -20, 1));
            }
            (Kind::BitExtender { out: o, ext }, p)
        }
        "Transistor" => {
            let (straight, _) = gate_sides(a);
            let far = loc(0, 0).step(a.facing(Facing::East), -40, 0);
            let p = vec![output(0, 0, w1), at(Dir::In, far, w1), at(Dir::In, straight, 1)];
            (Kind::Transistor { p_type: a.one_of("type", &[("p", true), ("n", false)]), width: w1 }, p)
        }
        "Transmission Gate" => {
            let (g0, g1) = gate_sides(a);
            let far = loc(0, 0).step(a.facing(Facing::East), -40, 0);
            let p = vec![output(0, 0, w1), at(Dir::In, far, w1), at(Dir::In, g0, 1), at(Dir::In, g1, 1)];
            (Kind::TransmissionGate { width: w1 }, p)
        }
        "Text" => (Kind::Inert, vec![]),
        "LED" => (Kind::Inert, vec![input(0, 0, 1)]),

        // ----- gates -----
        "AND Gate" => gate(And, false, 0),
        "OR Gate" => gate(Or, false, 0),
        "NAND Gate" => gate(And, true, 10),
        "NOR Gate" => gate(Or, true, 10),
        "XOR Gate" | "XNOR Gate" => {
            let op = a.one_of("xor", &[("1", One), ("odd", Xor)]);
            if name == "XOR Gate" {
                gate(op, false, 10)
            } else {
                gate(op, true, 20)
            }
        }
        "Odd Parity" => gate(Xor, false, 0),
        "Even Parity" => gate(Xor, true, 0),
        "NOT Gate" | "Buffer" => {
            let invert = name == "NOT Gate";
            let d = if invert && a.raw("size") != Some("20") { 30 } else { 20 };
            let i = loc(0, 0).step(a.facing(Facing::East), -d, 0);
            (Kind::Buffer { invert, out: a.out_mode(), width: w1, strict }, vec![output(0, 0, w1), at(Dir::In, i, w1)])
        }
        "Controlled Buffer" | "Controlled Inverter" => {
            let invert = name == "Controlled Inverter";
            let d = if invert && a.raw("size") != Some("20") { 10 } else { 0 };
            let back = a.facing(Facing::East).reverse();
            let side = if a.raw("control") == Some("left") { 10 } else { -10 };
            let p = vec![
                output(0, 0, w1),
                at(Dir::In, loc(0, 0).step(back, 20 + d, 0), w1),
                at(Dir::In, loc(0, 0).step(back, 10 + d, side), 1),
            ];
            (Kind::Controlled { invert, width: w1, strict }, p)
        }

        // ----- plexers -----
        "Multiplexer" => mux(a, ver),
        "Demultiplexer" => demux(a, ver),
        "Decoder" => decoder(a, ver),
        "Priority Encoder" => priority_encoder(a),
        "BitSelector" => bit_selector(a),

        // ----- arithmetic -----
        "Adder" | "Subtractor" => {
            let p = vec![in0, in1, output(0, 0, w8), input(-20, -20, 1), output(-20, 20, 1)];
            (if name == "Adder" { Kind::Adder { width: w8 } } else { Kind::Subtractor { width: w8 } }, p)
        }
        "Multiplier" | "Divider" => {
            let p = vec![in0, in1, output(0, 0, w8), input(-20, -20, w8), output(-20, 20, w8)];
            let kind = if name == "Divider" {
                Kind::Divider { width: w8, unsigned: unsigned() }
            } else {
                let (unsigned_a, unsigned_b) = a.one_of(
                    "mode",
                    &[
                        ("unsigned", (true, true)),
                        ("signedUnsigned", (false, true)),
                        ("twosComplement", (false, false)),
                    ],
                );
                Kind::Multiplier { width: w8, unsigned_a, unsigned_b }
            };
            (kind, p)
        }
        "Negator" => (Kind::Negator { width: w8 }, vec![input(-40, 0, w8), output(0, 0, w8)]),
        "Absolute" => (Kind::Absolute { width: w8 }, vec![input(-40, 0, w8), output(0, 0, w8), output(-20, 20, 1)]),
        "MinMax" => {
            (Kind::MinMax { width: w8, unsigned: unsigned() }, vec![in0, in1, output(0, -10, w8), output(0, 10, w8)])
        }
        "Comparator" => (
            Kind::Comparator { width: w8, unsigned: a.raw("mode") == Some("unsigned") },
            vec![in0, in1, output(0, -10, 1), output(0, 0, 1), output(0, 10, 1)],
        ),
        "Shifter" => {
            let mut dist = 1;
            while 1u32 << dist < w8 {
                dist += 1;
            }
            use Shift::*;
            let shift = a.one_of(
                "shift",
                &[
                    ("ll", LogicalLeft),
                    ("lr", LogicalRight),
                    ("ar", ArithmeticRight),
                    ("rl", RollLeft),
                    ("rr", RollRight),
                ],
            );
            (Kind::Shifter { width: w8, shift }, vec![in0, input(-40, 10, dist), output(0, 0, w8)])
        }
        "BitAdder" => {
            let n = a.int("inputs", 1, 1, 64) as i32;
            let mut out = 1;
            while 1i32 << out <= w8 as i32 * n {
                out += 1;
            }
            let (y, dy) = match n {
                1 => (0, 10),
                2 => (-10, 20),
                3 => (-10, 10),
                _ => (-((n - 1) / 2) * 10, 10),
            };
            let mut p = vec![output(0, 0, out)];
            p.extend((0..n).map(|i| input(-40, y + i * dy, w8)));
            (Kind::BitAdder { inputs: n as u32, out }, p)
        }
        "BitFinder" => {
            let mut out = 1;
            while 1u64 << out < w8 as u64 {
                out += 1;
            }
            let (high, want) = a.one_of(
                "type",
                &[("low1", (false, true)), ("high1", (true, true)), ("low0", (false, false)), ("high0", (true, false))],
            );
            (Kind::BitFinder { high, want, out }, vec![output(-20, 20, 1), output(0, 0, out), input(-40, 0, w8)])
        }

        // ----- memory -----
        "D Flip-Flop" => flip_flop(a, FlipFlop::D),
        "T Flip-Flop" => flip_flop(a, FlipFlop::T),
        "J-K Flip-Flop" => flip_flop(a, FlipFlop::JK),
        "S-R Flip-Flop" => flip_flop(a, FlipFlop::SR),
        "Register" => {
            let p = if a.classic() {
                vec![output(0, 0, w8), input(-30, 0, w8), input(-20, 20, 1), input(-10, 20, 1), input(-30, 10, 1)]
            } else {
                vec![output(60, 30, w8), input(0, 30, w8), input(0, 70, 1), input(30, 90, 1), input(0, 50, 1)]
            };
            (Kind::Register { width: w8, trigger: a.trigger(true) }, p)
        }
        "Counter" => counter(a, w8),
        "Shift Register" => shift_register(a, w1),
        "Random" => {
            let p = if a.classic() {
                vec![output(40, 20, w8), input(10, 40, 1), input(0, 30, 1), input(30, 40, 1)]
            } else {
                vec![output(80, 80, w8), input(0, 50, 1), input(0, 40, 1), input(0, 30, 1)]
            };
            let seed = a.int("seed", 0, i32::MIN as i64, i32::MAX as i64) as i32 as u32;
            (Kind::Random { width: w8, trigger: a.trigger(false), seed }, p)
        }
        "RAM" => ram(a, prj.holy_cross),
        "ROM" => rom(a),
        "74123" => return Err("component '74123' is not supported: its pulses last for some real time".into()),
        _ if ttl::find(name).is_some() => dip(a, ttl::find(name).unwrap()),
        _ => return Err(format!("component '{name}' is not supported by the Rust core yet")),
    })
}

/// Gate positions of the transistor-like components: the side selected by
/// `selloc`, then the opposite one.
fn gate_sides(a: &Get) -> (Loc, Loc) {
    let f = a.facing(Facing::East);
    let (dx, dy) = match f {
        Facing::North => (0, 1),
        Facing::East => (-1, 0),
        Facing::South => (0, -1),
        Facing::West => (1, 0),
    };
    let top_right = a.raw("selloc") != Some("bl");
    let flip = matches!(f, Facing::North | Facing::West) == top_right;
    let p = loc(20 * (dx + dy), 20 * (dy - dx));
    let q = loc(20 * (dx - dy), 20 * (dx + dy));
    if flip {
        (p, q)
    } else {
        (q, p)
    }
}

fn pin(a: &Get) -> Built {
    let width = a.bits("width", 1);
    let output_pin = match a.raw("type") {
        Some(t) => t == "output",
        None => a.flag("output", false),
    };
    let behavior = a.raw("behavior").or_else(|| match a.raw("pull") {
        Some("up") => Some("pullup"),
        Some("down") => Some("pulldown"),
        _ if a.flag("tristate", false) => Some("tristate"),
        _ => None,
    });
    let pull = match behavior {
        Some("pullup") => Pull::Up,
        Some("pulldown") => Pull::Down,
        _ => Pull::None,
    };
    let dir = if output_pin { Dir::In } else { Dir::Out };
    (
        Kind::Pin { output: output_pin, pull, tristate: behavior == Some("tristate"), width },
        vec![port(dir, 0, 0, width)],
    )
}

fn splitter(a: &Get, ver: Version) -> Built {
    let fanout = a.int("fanout", 2, 1, 64) as u32;
    let width = a.bits("incoming", 2);
    // Attributes are applied in file-independent order: fanout clamps the
    // default two-bit distribution, a new width redistributes evenly.
    let mut end: Vec<u32> = if width == 2 {
        vec![1, 2.min(fanout)]
    } else if fanout >= width {
        (1..=width).collect()
    } else {
        let (each, extra) = (width / fanout, width % fanout);
        (0..fanout).flat_map(|e| vec![e + 1; (each + u32::from(e < extra)) as usize]).collect()
    };
    for (i, e) in end.iter_mut().enumerate() {
        let v = match a.raw(&format!("bit{i}")) {
            None => Some(i as i64 + 1),
            Some("none") => Some(0),
            Some(s) => s.parse::<i64>().ok().map(|v| v + 1),
        };
        if let Some(v) = v.filter(|v| (0..=fanout as i64).contains(v)) {
            *e = v as u32;
        }
    }
    let mut end_width = vec![0; fanout as usize + 1];
    let bits = end
        .iter()
        .map(|&e| {
            let t = end_width[e as usize];
            end_width[e as usize] += 1;
            (e, t)
        })
        .collect();

    let justify = match a.raw("appear") {
        Some("center") | Some("legacy") => 0,
        Some("right") => 1,
        Some("left") => -1,
        _ if ver < Version::release(2, 6, 4) => 0,
        _ => -1,
    };
    let gap = a.int("spacing", 1, 1, 9) as i32 * 10;
    let n = fanout as i32;
    let facing = a.facing(Facing::East);
    let far = 10 + gap * (n - 1);
    let (first, delta) = if facing.vertical() {
        let m = if facing == Facing::North { 1 } else { -1 };
        let x = match m * justify {
            0 => gap * ((n + 1) / 2 - 1),
            j if j < 0 => -10,
            _ => far,
        };
        (loc(x, -m * 20), loc(-gap, 0))
    } else {
        let m = if facing == Facing::West { -1 } else { 1 };
        let y = match m * justify {
            0 => -gap * (n / 2),
            j if j > 0 => 10,
            _ => -far,
        };
        (loc(m * 20, y), loc(0, gap))
    };
    let mut ports = vec![port(Dir::InOut, 0, 0, width)];
    ports.extend(
        (0..n).map(|i| port(Dir::InOut, first.x + i * delta.x, first.y + i * delta.y, end_width[i as usize + 1])),
    );
    (Kind::Splitter(Rc::new(Splitter { bits })), ports)
}

/// `bonus` is the extra body length of the gate shape.
fn gate(a: &Get, op: GateOp, invert: bool, bonus: i32) -> Built {
    let width = a.bits("width", 1);
    let size = a.one_of("size", &[("50", 50), ("30", 30), ("70", 70)]);
    let n = a.int("inputs", 2, 2, 64) as i32;
    let facing = a.facing(Facing::East);
    let mut negated = 0u64;
    for i in 0..n {
        // The original shifts a 32-bit one, so inputs 32.. alias 0..
        let bit = 1i32.wrapping_shl(i as u32) as i64 as u64;
        if a.flag(&format!("negate{i}"), false) {
            negated |= bit;
        } else {
            negated &= !bit;
        }
    }
    let (start, dist, lower_even) = if n <= 3 {
        if size < 40 {
            (-5, 10, 10)
        } else if size < 60 || n <= 2 {
            (-10, 20, 20)
        } else {
            (-15, 30, 30)
        }
    } else if n == 4 && size >= 60 {
        (-5, 20, 0)
    } else {
        (-5, 10, 10)
    };
    let mut ports = vec![output(0, 0, width)];
    for i in 0..n {
        let dy = if n % 2 == 1 {
            start * (n - 1) + dist * i
        } else {
            start * n + dist * i + if i >= n / 2 { lower_even } else { 0 } - if n == 4 && size >= 60 { 10 } else { 0 }
        };
        let dx = size + bonus + if negated >> i & 1 == 1 { 10 } else { 0 };
        let l = match facing {
            Facing::North => loc(dy, dx),
            Facing::South => loc(dy, -dx),
            Facing::West => loc(dx, dy),
            Facing::East => loc(-dx, dy),
        };
        ports.push(at(Dir::In, l, width));
    }
    (Kind::Gate { op, invert, negated, out: a.out_mode(), width }, ports)
}

fn bottom_left(a: &Get) -> bool {
    a.raw("selloc") != Some("tr")
}

fn disabled_zero(a: &Get) -> bool {
    a.raw("disabled") != Some("Z")
}

/// Positions of the 2^sel data ports and the select port of a plexer whose
/// data side is `depth` away from the origin on the side `to`.
fn plexer_ports(to: Facing, n: i32, depth: i32, sel_depth: i32, bl: bool) -> (Vec<Loc>, Loc) {
    let sel_mult = if bl { 1 } else { -1 };
    let half = if n == 2 { 10 } else { n / 2 * 10 };
    let pitch = if n == 2 { 20 } else { 10 };
    // The side of the select port grows with the last data port, except that
    // rows are not symmetric around the origin for more than two inputs.
    let sel_side = if n == 2 { 20 } else { half };
    let place = |along: i32, across: i32| match to {
        Facing::East => loc(along, across),
        Facing::West => loc(-along, across),
        Facing::North => loc(across, -along),
        Facing::South => loc(across, along),
    };
    let data = (0..n).map(|i| place(depth, -half + pitch * i)).collect();
    let across = if to.vertical() { -sel_mult * sel_side } else { sel_mult * sel_side };
    (data, place(sel_depth, across))
}

fn mux(a: &Get, ver: Version) -> Built {
    let width = a.bits("width", 1);
    let sel = a.bits_in("select", 1, 1, 8);
    let n = 1i32 << sel;
    let wide = a.raw("size") != Some("20");
    let facing = a.facing(Facing::East);
    let enable = a.flag("enable", ver <= Version::release(3, 6, 1));
    let bl = bottom_left(a);
    let depth = if !wide {
        20
    } else if n == 2 {
        30
    } else {
        40
    };
    let (data, mut s) = plexer_ports(facing.reverse(), n, depth, if wide { 20 } else { 10 }, bl);
    if !wide && n > 2 {
        if facing.vertical() && bl {
            s.x -= 10;
        } else if !facing.vertical() && !bl {
            s.y -= 10;
        }
    }
    let mut p: Vec<Port> = data.into_iter().map(|l| at(Dir::In, l, width)).collect();
    p.push(at(Dir::In, s, sel));
    if enable {
        p.push(at(Dir::In, s.step(facing, 10, 0), 1));
    }
    p.push(output(0, 0, width));
    (Kind::Mux { sel, enable, disabled_zero: disabled_zero(a), width }, p)
}

fn demux(a: &Get, ver: Version) -> Built {
    let width = a.bits("width", 1);
    let sel = a.bits_in("select", 1, 1, 8);
    let n = 1i32 << sel;
    let facing = a.facing(Facing::East);
    let enable = a.flag("enable", ver <= Version::release(3, 6, 1));
    let (data, s) = plexer_ports(facing, n, if n == 2 { 30 } else { 40 }, 20, bottom_left(a));
    let mut p: Vec<Port> = data.into_iter().map(|l| at(Dir::Out, l, width)).collect();
    p.push(at(Dir::In, s, sel));
    if enable {
        p.push(at(Dir::In, s.step(facing, -10, 0), 1));
    }
    p.push(input(0, 0, width));
    let tristate = a.flag("tristate", false);
    (Kind::Demux { sel, enable, disabled_zero: disabled_zero(a), tristate, width, data: true }, p)
}

fn decoder(a: &Get, ver: Version) -> Built {
    let sel = a.bits_in("select", 1, 1, 8);
    let n = 1i32 << sel;
    let facing = a.facing(Facing::East);
    let enable = a.flag("enable", ver >= Version::release(2, 6, 4));
    let bl = bottom_left(a);
    let (depth, first, pitch) = match (n, facing.vertical() == bl) {
        // `true`: outputs lie towards positive coordinates
        (2, true) => (10, 10, 20),
        (2, false) => (10, -30, 20),
        (_, true) => (20, 0, 10),
        (_, false) => (20, -10 * n, 10),
    };
    let mut p: Vec<Port> = (0..n)
        .map(|i| {
            let c = first + pitch * i;
            let l = match facing {
                Facing::North => loc(c, -depth),
                Facing::South => loc(c, depth),
                Facing::West => loc(-depth, c),
                Facing::East => loc(depth, c),
            };
            at(Dir::Out, l, 1)
        })
        .collect();
    p.push(input(0, 0, sel));
    if enable {
        p.push(at(Dir::In, loc(0, 0).step(facing, -10, 0), 1));
    }
    let tristate = a.flag("tristate", false);
    (Kind::Demux { sel, enable, disabled_zero: disabled_zero(a), tristate, width: 1, data: false }, p)
}

fn priority_encoder(a: &Get) -> Built {
    let sel = a.bits_in("select", 3, 1, 8);
    let n = 1i32 << sel;
    let facing = a.facing(Facing::East);
    let back = if matches!(facing, Facing::North | Facing::West) { 40 } else { -40 };
    let first = -5 * n + 10;
    let place = |depth, across| if facing.vertical() { loc(across, depth) } else { loc(depth, across) };
    let mut p: Vec<Port> = (0..n).map(|i| at(Dir::In, place(back, first + 10 * i), 1)).collect();
    p.push(output(0, 0, sel));
    p.push(at(Dir::In, place(back / 2, first + 10 * n), 1));
    p.push(at(Dir::Out, place(back / 2, first - 10), 1));
    p.push(at(Dir::Out, place(0, 10), 1));
    (Kind::PriorityEncoder { sel, disabled_zero: disabled_zero(a) }, p)
}

fn bit_selector(a: &Get) -> Built {
    let width = a.bits("width", 8);
    let group = a.bits("group", 1);
    let mut groups = (width + group - 1) / group - 1;
    let mut sel = 1;
    while groups > 1 {
        groups >>= 1;
        sel += 1;
    }
    let bl = bottom_left(a);
    let facing = a.facing(Facing::East);
    let s = match facing {
        Facing::West => loc(10, if bl { -10 } else { 10 }),
        Facing::North => loc(if bl { -10 } else { 10 }, 10),
        Facing::South => loc(if bl { -10 } else { 10 }, -10),
        Facing::East => loc(-10, if bl { 10 } else { -10 }),
    };
    let i = loc(0, 0).step(facing, -30, 0);
    (Kind::BitSelector { group }, vec![output(0, 0, group), at(Dir::In, i, width), at(Dir::In, s, sel)])
}

fn flip_flop(a: &Get, kind: FlipFlop) -> Built {
    let two = matches!(kind, FlipFlop::JK | FlipFlop::SR);
    let trigger = a.trigger(matches!(kind, FlipFlop::D | FlipFlop::SR));
    let mut p = match (a.classic(), two) {
        (true, false) => vec![input(-40, 20, 1), input(-40, 0, 1)],
        (true, true) => vec![input(-40, 0, 1), input(-40, 20, 1), input(-40, 10, 1)],
        (false, false) => vec![input(-10, 10, 1), input(-10, 50, 1)],
        (false, true) => vec![input(-10, 10, 1), input(-10, 30, 1), input(-10, 50, 1)],
    };
    p.extend(if a.classic() {
        [output(0, 0, 1), output(0, 20, 1), input(-10, 30, 1), input(-30, 30, 1)]
    } else {
        [output(50, 10, 1), output(50, 50, 1), input(20, 60, 1), input(20, 0, 1)]
    });
    (Kind::FlipFlop { kind, trigger }, p)
}

fn counter(a: &Get, w: u32) -> Built {
    let p = if a.classic() {
        vec![
            output(0, 0, w),
            input(-30, 0, w),
            input(-20, 20, 1),
            input(-10, 20, 1),
            input(-30, -10, 1),
            input(-20, -20, 1),
            input(-30, 10, 1),
            output(0, 10, 1),
        ]
    } else {
        let right = 40 + 150 + (w as i32 - 8) / 5 * 10;
        let y = if w == 1 { 120 } else { 110 };
        vec![
            output(right, y, w),
            input(0, y, w),
            input(0, 80, 1),
            input(0, 20, 1),
            input(0, 30, 1),
            input(0, 50, 1),
            input(0, 70, 1),
            output(right, 50, 1),
        ]
    };
    let goal = a.one_of(
        "ongoal",
        &[("wrap", Goal::Wrap), ("stay", Goal::Stay), ("continue", Goal::Continue), ("load", Goal::Load)],
    );
    let max = a.hex("max", 0xff) & crate::value::mask(w);
    (Kind::Counter { width: w, trigger: a.trigger(false), max, goal }, p)
}

fn shift_register(a: &Get, w: u32) -> Built {
    let len = a.int("length", 8, 1, 64) as i32;
    let parallel = a.flag("parallel", true);
    let classic = a.classic();
    let (mut p, taps) = if classic {
        let right = if parallel { 20 + 10 * len } else { 30 };
        (vec![input(0, 0, w), input(0, -10, 1), input(0, 10, 1), input(10, 20, 1), output(right, 0, w)], len)
    } else {
        (
            vec![input(0, 80, w), input(0, 40, 1), input(0, 50, 1), input(0, 20, 1), output(120, 70 + 20 * len, w)],
            len - 1,
        )
    };
    if parallel {
        p.push(if classic { input(10, -20, 1) } else { input(0, 30, 1) });
        for i in 0..len {
            if classic {
                p.push(input(20 + 10 * i, -20, w));
                p.push(output(20 + 10 * i, 20, w));
            } else {
                p.push(input(0, 90 + 20 * i, w));
                if i < taps {
                    p.push(output(120, 90 + 20 * i, w));
                }
            }
        }
    }
    let kind =
        Kind::ShiftRegister { width: w, trigger: a.trigger(false), len: len as u32, parallel, taps: taps as u32 };
    (kind, p)
}

fn lines(a: &Get) -> usize {
    a.one_of("line", &[("single", 1), ("dual", 2), ("quad", 4), ("octo", 8)])
}

fn ram(a: &Get, holy_cross: bool) -> Built {
    let classic = a.classic();
    let addr_bits = a.bits_in("addrWidth", 8, 2, 24);
    let width = a.bits("dataWidth", 8);
    let line_enables = match a.raw("enables") {
        Some("line") => true,
        Some("byte") => false,
        _ => holy_cross,
    };
    let trigger = a.trigger(true);
    let edge = matches!(trigger, Trigger::Rising | Trigger::Falling);
    let n = if line_enables { lines(a) } else { 1 };
    let byte_enables = !line_enables && edge && width > 8 && a.raw("byteenables") == Some("byteEnables");
    let n_be = if byte_enables { (width as usize + 7) / 8 } else { 0 };
    let n_le = if n > 1 { n } else { 0 };
    let bus = a.raw("databus");
    let separate = bus != Some("bidir");

    let mut p = vec![input(0, 10, addr_bits)];
    let extra = if line_enables {
        (if classic { 0 } else { 30 }) + 10 * n_le
    } else {
        20 + (if edge { 10 } else { 0 }) + 10 * n_be
    } as i32;
    let y = 60 + extra + if !classic && width == 1 { 10 } else { 0 };
    let right = if classic || separate { 240 } else { 250 };
    let dir = if separate { Dir::Out } else { Dir::InOut };
    let data_out = p.len();
    p.extend((0..n as i32).map(|i| port(dir, right, y + 10 * i, width)));
    let data_in = if separate { p.len() } else { data_out };
    if separate {
        p.extend((0..n as i32).map(|i| input(0, y + 10 * i, width)));
    }
    let compact = line_enables && classic;
    let oe = (!separate || !line_enables).then(|| {
        p.push(input(0, if compact { 20 } else { 60 }, 1));
        p.len() - 1
    });
    let we = p.len();
    p.push(input(0, if compact { 30 } else { 50 }, 1));
    let base = if compact { 40 } else { 70 };
    let clk = (line_enables || edge).then(|| {
        p.push(input(0, base + 10 * (n_le + n_be) as i32, 1));
        p.len() - 1
    });
    let le = p.len();
    p.extend((0..n_le as i32).map(|i| input(0, base + 10 * i, 1)));
    let be = p.len();
    p.extend((0..n_be as i32).map(|i| input(0, 70 + (n_be as i32 - i - 1) * 10, 1)));
    let clr = a.flag("clearpin", false).then(|| {
        p.push(input(40, 0, 1));
        p.len() - 1
    });
    let cfg = RamCfg {
        addr_bits,
        width,
        line_enables,
        trigger,
        async_read: !edge || a.flag("asyncread", false),
        read_after_write: a.raw("readbehav") != Some("war"),
        separate,
        controlled: bus == Some("bibusControlled"),
        misaligned: a.flag("misaligned", false),
        lines: n,
        data_out,
        data_in,
        oe,
        we,
        clk,
        le,
        be,
        n_be,
        clr,
    };
    (Kind::Ram(Rc::new(cfg)), p)
}

fn rom(a: &Get) -> Built {
    let addr_bits = a.bits_in("addrWidth", 8, 2, 24);
    let width = a.bits("dataWidth", 8);
    let n = lines(a);
    let y = 60 + if !a.classic() && width == 1 { 10 } else { 0 };
    let mut p = vec![input(0, 10, addr_bits)];
    p.extend((0..n as i32).map(|i| output(240, y + 10 * i, width)));
    let words = a.raw("contents").and_then(|c| crate::hex::rom_contents(c, addr_bits, width)).unwrap_or_default();
    (Kind::Rom(Rc::new(RomCfg { addr_bits, width, lines: n, misaligned: a.flag("misaligned", false), words })), p)
}
