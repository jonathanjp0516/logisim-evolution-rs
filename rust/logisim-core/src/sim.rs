//! The event-driven simulator.
//!
//! Time advances in the same integer steps as in the original, and the order
//! "apply all events of this instant, settle the nets, evaluate the affected
//! components" is kept, so transients and oscillation limits agree too.

use crate::component::*;
use crate::netlist::{gate_delay, CellKind, Net, Netlist, NONE};
use crate::ttl;
use crate::value::{mask, Value};

struct Event {
    slot: u32,
    value: Value,
}

/// Stands for "no event yet"; no real value has this width.
const NEVER: Value = Value { error: 0, unknown: 0, value: 0, width: u8::MAX as _ };

/// Stands for "some event, no matter which".
const ANY: Value = Value { error: 1, unknown: 1, value: 1, width: u8::MAX as _ };

/// Pending events, bucketed by the instant they are due.
struct Wheel {
    buckets: Vec<Vec<Event>>,
    /// One bit per bucket. A bucket can be marked without holding an event:
    /// the instant still counts as a step.
    marked: Vec<u64>,
    now: usize,
    count: usize,
}

impl Wheel {
    fn new(max_delay: usize) -> Wheel {
        let n = (max_delay + 1).next_power_of_two().max(64);
        Wheel { buckets: (0..n).map(|_| vec![]).collect(), marked: vec![0; n / 64], now: 0, count: 0 }
    }
    #[inline]
    fn mark(&mut self, delay: u32) -> usize {
        let t = (self.now + delay as usize) & (self.buckets.len() - 1);
        let bit = 1u64 << (t % 64);
        let w = &mut self.marked[t / 64];
        self.count += usize::from(*w & bit == 0);
        *w |= bit;
        t
    }
    /// Moves to the next marked instant.
    #[inline]
    fn advance(&mut self) -> usize {
        let n = self.marked.len();
        let start = (self.now + 1) & (self.buckets.len() - 1);
        let mut w = start / 64;
        let mut word = self.marked[w] & (u64::MAX << (start % 64));
        while word == 0 {
            w = (w + 1) & (n - 1);
            word = self.marked[w];
        }
        self.now = w * 64 + word.trailing_zeros() as usize;
        self.marked[w] &= !(1 << (self.now % 64));
        self.count -= 1;
        self.now
    }
    fn clear(&mut self) {
        self.buckets.iter_mut().for_each(Vec::clear);
        self.marked.fill(0);
        self.count = 0;
        self.now = 0;
    }
}

struct Xoshiro([u64; 4]);

impl Xoshiro {
    fn new(seed: u64) -> Self {
        let mut s = seed;
        Xoshiro([0; 4].map(|_: u64| {
            s = s.wrapping_add(0x9E3779B97F4A7C15);
            let v = (s ^ (s >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            let v = (v ^ (v >> 27)).wrapping_mul(0x94D049BB133111EB);
            v ^ (v >> 31)
        }))
    }
    fn current(&self) -> u64 {
        self.0[0].wrapping_add(self.0[3]).rotate_left(23).wrapping_add(self.0[0])
    }
    fn step(&mut self) {
        let s = &mut self.0;
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
    }
}

enum State {
    None,
    /// Value an input pin was told to drive, before its pull behaviour.
    Pin(Value),
    Clock(Option<Value>),
    /// Flip-flops, registers and counters.
    Latch {
        last: Value,
        value: Value,
    },
    Shift {
        last: Value,
        pos: usize,
        stages: Vec<Value>,
    },
    Random {
        last: Value,
        last_reset: Value,
        seed: u64,
        gen: Xoshiro,
    },
    Ram {
        last: Value,
        words: Vec<u64>,
        written: bool,
    },
    Ttl(Box<ttl::Mem>),
    /// Contents loaded over those of the project file.
    Rom(Option<Vec<u64>>),
}

fn random_seed(cfg: u32) -> u64 {
    if cfg != 0 {
        return cfg as u64;
    }
    // As in the original, an unset seed means a different sequence each run.
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

impl State {
    fn init(kind: &CellKind) -> State {
        let latch = |w| State::Latch { last: Value::FALSE, value: Value::known(w, 0) };
        let pin = |tristate, w| State::Pin(if tristate { Value::unknown(w) } else { Value::known(w, 0) });
        match kind {
            CellKind::LinkIn { tristate, width, .. } => pin(*tristate, *width),
            CellKind::LinkOut => State::None,
            CellKind::Std(k) => match k {
                Kind::Pin { tristate, width, .. } => pin(*tristate, *width),
                Kind::Clock(_) => State::Clock(None),
                Kind::FlipFlop { .. } => latch(1),
                Kind::Register { width, .. } | Kind::Counter { width, .. } => latch(*width),
                Kind::ShiftRegister { width, len, .. } => {
                    State::Shift { last: Value::FALSE, pos: 0, stages: vec![Value::known(*width, 0); *len as usize] }
                }
                Kind::Random { seed, .. } => {
                    let seed = random_seed(*seed);
                    State::Random { last: Value::FALSE, last_reset: Value::UNKNOWN, seed, gen: Xoshiro::new(seed) }
                }
                Kind::Ram(cfg) => {
                    // Storage comes in pages of 4096 words, so an access that is
                    // not aligned can reach beyond the end of a small memory.
                    let spill = if cfg.addr_bits < 12 { cfg.lines } else { 0 };
                    State::Ram { last: Value::FALSE, words: vec![0; (1 << cfg.addr_bits) + spill], written: false }
                }
                Kind::Rom(_) => State::Rom(None),
                Kind::Ttl { chip, .. } => State::Ttl(Box::new(ttl::Mem::new(chip))),
                _ => State::None,
            },
        }
    }
}

/// Records the new clock level and tells whether it triggers.
#[inline]
fn clocked(last: &mut Value, new: Value, trigger: Trigger) -> bool {
    let old = std::mem::replace(last, new);
    match trigger {
        Trigger::Rising => old == Value::FALSE && new == Value::TRUE,
        Trigger::Falling => old == Value::TRUE && new == Value::FALSE,
        Trigger::High => new == Value::TRUE,
        Trigger::Low => new == Value::FALSE,
    }
}

pub struct Sim<'a> {
    nl: &'a Netlist,
    /// Settled value per net.
    val: Vec<Value>,
    /// What the drivers of a net give without looking through splitters.
    /// Only kept for nets that touch a splitter.
    local: Vec<Value>,
    /// What each driver currently puts on its net, and what it will have put
    /// there once all its pending events are done.
    driven: Vec<Value>,
    scheduled: Vec<Value>,
    /// Whether the slot has not been driven by any event yet.
    silent: Vec<bool>,
    state: Vec<State>,
    wheel: Wheel,
    /// Nets whose drivers changed; nets to resettle; cells to evaluate.
    touched: Vec<u32>,
    net_flag: Vec<bool>,
    spliced: Vec<u32>,
    dirty: Vec<u32>,
    cell_flag: Vec<bool>,
    /// Circuits come to life one level per step, like the lazily created
    /// circuit states of the original.
    level: usize,
    oscillating: bool,
    ticks: i32,
    noise_shift: u32,
    noise_wait: u32,
    noise: Xoshiro,
    pub steps: u64,
}

impl<'a> Sim<'a> {
    pub fn new(nl: &'a Netlist) -> Sim<'a> {
        let noise_shift = if nl.sim_rand > 1 { 32 - (nl.sim_rand - 1).leading_zeros() } else { 0 };
        let blank: Vec<Value> = nl.nets.iter().map(|n| Value::unknown(n.width)).collect();
        let slots: Vec<Value> = nl.slot_net.iter().map(|&n| blank[n as usize]).collect();
        let mut sim = Sim {
            nl,
            local: blank.clone(),
            val: blank,
            driven: slots.clone(),
            scheduled: vec![NEVER; slots.len()],
            silent: vec![true; slots.len()],
            state: nl.cells.iter().map(|c| State::init(&c.kind)).collect(),
            wheel: Wheel::new((nl.max_delay << noise_shift) as usize + 1),
            touched: vec![],
            net_flag: vec![false; nl.nets.len()],
            spliced: vec![],
            dirty: vec![],
            cell_flag: vec![false; nl.cells.len()],
            level: 0,
            oscillating: false,
            ticks: 0,
            noise_shift,
            noise_wait: 0,
            noise: Xoshiro::new(1),
            steps: 0,
        };
        sim.dirty.reserve(nl.cells.len());
        sim
    }

    /// Back to the state of a fresh simulator.
    pub fn reset(&mut self) {
        for (i, n) in self.nl.nets.iter().enumerate() {
            self.val[i] = Value::unknown(n.width);
        }
        self.local.copy_from_slice(&self.val);
        for (s, &n) in self.nl.slot_net.iter().enumerate() {
            self.driven[s] = self.val[n as usize];
        }
        self.scheduled.fill(NEVER);
        self.silent.fill(true);
        for (s, c) in self.state.iter_mut().zip(&self.nl.cells) {
            match s {
                State::None => {}
                State::Ram { last, written: false, .. } => *last = Value::FALSE,
                _ => *s = State::init(&c.kind),
            }
        }
        self.wheel.clear();
        for c in self.dirty.drain(..) {
            self.cell_flag[c as usize] = false;
        }
        self.level = 0;
        self.oscillating = false;
        self.ticks = 0;
    }

    pub fn is_oscillating(&self) -> bool {
        self.oscillating
    }

    /// Sets the value of an input pin of the top circuit.
    pub fn drive_pin(&mut self, pin: usize, v: Value) {
        let cell = self.nl.pins[pin].cell;
        self.state[cell as usize] = State::Pin(v);
        self.mark_cell(cell);
    }

    /// The value shown by an output pin of the top circuit.
    pub fn read_pin(&self, pin: usize) -> Value {
        let p = &self.nl.pins[pin];
        self.val[p.net as usize].extend(p.width, Value::UNKNOWN)
    }

    pub fn load_memory(&mut self, index: usize, image: Vec<u64>) {
        let cell = self.nl.memories[index].cell;
        match &mut self.state[cell as usize] {
            State::Ram { words, written, .. } => {
                words.fill(0);
                words[..image.len()].copy_from_slice(&image);
                *written = true;
            }
            State::Rom(over) => *over = Some(image),
            _ => unreachable!("memories are RAM or ROM"),
        }
        self.mark_cell(cell);
    }

    pub fn memory_size(&self, index: usize) -> (u32, u32) {
        match &self.nl.cells[self.nl.memories[index].cell as usize].kind {
            CellKind::Std(Kind::Ram(c)) => (c.addr_bits, c.width),
            CellKind::Std(Kind::Rom(c)) => (c.addr_bits, c.width),
            _ => unreachable!("memories are RAM or ROM"),
        }
    }

    /// Runs until nothing is pending or the step limit says "oscillating".
    pub fn propagate(&mut self) {
        self.settle();
        self.evaluate();
        let mut iterations = 0;
        self.oscillating = false;
        while self.wheel.count > 0 {
            iterations += 1;
            if iterations >= self.nl.sim_limit {
                self.oscillating = true;
                return;
            }
            let t = self.wheel.advance();
            let mut bucket = std::mem::take(&mut self.wheel.buckets[t]);
            for e in bucket.drain(..) {
                let s = e.slot as usize;
                if self.driven[s] != e.value || self.silent[s] {
                    self.silent[s] = false;
                    self.driven[s] = e.value;
                    let n = self.nl.slot_net[s];
                    if !std::mem::replace(&mut self.net_flag[n as usize], true) {
                        self.touched.push(n);
                    }
                }
            }
            self.wheel.buckets[t] = bucket;
            self.settle();
            self.evaluate();
        }
        self.steps += iterations as u64;
    }

    /// Advances all clocks by half a cycle.
    pub fn toggle_clocks(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        for &c in &self.nl.clocks {
            let cell = &self.nl.cells[c as usize];
            let CellKind::Std(Kind::Clock(cfg)) = &cell.kind else { continue };
            if cell.depth as usize > self.level {
                continue; // its circuit has not been created yet
            }
            let new = Some(clock_level(cfg, self.ticks));
            let State::Clock(s) = &mut self.state[c as usize] else { continue };
            if *s != new {
                *s = new;
                self.mark_cell(c);
            }
        }
    }

    #[inline]
    fn mark_cell(&mut self, cell: u32) {
        if !std::mem::replace(&mut self.cell_flag[cell as usize], true) {
            self.dirty.push(cell);
        }
    }

    #[inline]
    fn drivers(&self, n: &Net) -> Value {
        let d = &self.driven[n.drivers.0 as usize..n.drivers.1 as usize];
        match d {
            [] => Value::unknown(n.width),
            [v] => *v,
            [first, rest @ ..] => rest.iter().fold(*first, |a, b| a.combine(*b)),
        }
    }

    fn resolve(&self, i: usize, n: &Net) -> Value {
        let mut v = self.local[i];
        for s in &self.nl.segments[n.segments.0 as usize..n.segments.1 as usize] {
            let o = self.local[s.net as usize];
            let shifted = |x: u64| if s.shift >= 0 { x >> s.shift } else { x << -s.shift };
            v = v.combine(Value {
                error: shifted(o.error) & s.mask,
                unknown: (shifted(o.unknown) & s.mask) | (mask(n.width) & !s.mask),
                value: shifted(o.value) & s.mask,
                width: n.width,
            });
        }
        v
    }

    #[inline]
    fn publish(&mut self, i: usize, n: &Net, v: Value) {
        let v = if n.pulls != NONE && v.unknown != 0 { self.nl.pulls[n.pulls as usize].apply(v) } else { v };
        // The sinks run even if the net keeps its value: Java forgets the old
        // value as soon as one driver changes, and those extra runs decide at
        // which step an oscillating circuit is stopped.
        self.val[i] = v;
        for s in &self.nl.sinks[n.sinks.0 as usize..n.sinks.1 as usize] {
            if s.unless_drives == NONE
                || self.driven[s.unless_drives as usize] != v
                || self.silent[s.unless_drives as usize]
            {
                self.mark_cell(s.cell);
            }
        }
    }

    /// Brings the net values up to date after driver changes.
    fn settle(&mut self) {
        let nl = self.nl;
        if let Some(&(from, to)) = nl.net_levels.get(self.level) {
            for n in from..to {
                if !std::mem::replace(&mut self.net_flag[n as usize], true) {
                    self.touched.push(n);
                }
            }
        }
        let mut touched = std::mem::take(&mut self.touched);
        for &i in &touched {
            let n = &nl.nets[i as usize];
            self.net_flag[i as usize] = false;
            let v = self.drivers(n);
            if n.segments.0 == n.segments.1 && n.dependents.0 == n.dependents.1 {
                self.publish(i as usize, n, v);
            } else {
                self.local[i as usize] = v;
                self.spliced.push(i);
            }
        }
        touched.clear();
        self.touched = touched;
        if self.spliced.is_empty() {
            return;
        }
        let mut todo = std::mem::take(&mut self.spliced);
        let own = todo.len();
        for k in 0..own {
            self.net_flag[todo[k] as usize] = true;
        }
        for k in 0..own {
            let n = &nl.nets[todo[k] as usize];
            for &d in &nl.dependents[n.dependents.0 as usize..n.dependents.1 as usize] {
                if !std::mem::replace(&mut self.net_flag[d as usize], true) {
                    todo.push(d);
                }
            }
        }
        for &i in &todo {
            let n = &nl.nets[i as usize];
            self.net_flag[i as usize] = false;
            let v = self.resolve(i as usize, n);
            // A net of a deeper circuit that does not exist yet stays blank.
            self.publish(i as usize, n, v);
        }
        todo.clear();
        self.spliced = todo;
    }

    /// Evaluates every cell whose inputs changed.
    fn evaluate(&mut self) {
        let nl = self.nl;
        if let Some(cells) = nl.cell_levels.get(self.level) {
            for &c in cells {
                self.mark_cell(c);
            }
            // Subcircuits get their first look at the outside right away.
            for &c in nl.cell_levels.get(self.level + 1).into_iter().flatten() {
                if !matches!(nl.cells[c as usize].kind, CellKind::Std(_)) {
                    self.mark_cell(c);
                }
            }
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        for &c in &dirty {
            self.cell_flag[c as usize] = false;
            self.eval(c as usize);
        }
        dirty.clear();
        self.dirty = dirty;
        self.level += 1;
    }

    /// Schedules `value` on port `p` (an index into `port_slot`).
    #[inline]
    fn set(&mut self, p: usize, value: Value, delay: u32) {
        let mut delay = delay;
        if self.noise_shift > 0 {
            delay <<= self.noise_shift;
            if self.noise_wait > 0 {
                self.noise_wait -= 1;
            } else {
                delay += 1;
                self.noise.step();
                self.noise_wait = (self.noise.current() & ((1 << self.noise_shift) - 1)) as u32;
            }
        }
        let t = self.wheel.mark(delay);
        let slot = self.nl.port_slot[p];
        if slot == NONE {
            return;
        }
        if value.width == 0 && self.scheduled[slot as usize] == NEVER {
            return; // nothing after nothing is no change
        }
        let width = self.driven[slot as usize].width;
        let value = if value.width == width {
            value
        } else if value.width == 0 {
            Value::unknown(width)
        } else {
            Value::new(width, value.error, value.unknown, value.value)
        };
        // A port always uses the same delay, so its events stay in order and
        // repeating the last one changes nothing.
        if self.scheduled[slot as usize] == value && self.noise_shift == 0 {
            return;
        }
        self.scheduled[slot as usize] = value;
        self.wheel.buckets[t].push(Event { slot, value });
    }

    #[inline]
    fn get(&self, p: usize) -> Value {
        self.val[self.nl.port_net[p] as usize]
    }

    fn eval_pin(&mut self, c: usize, p: usize, pull: Pull) {
        let State::Pin(v) = self.state[c] else { unreachable!() };
        let drive = match pull {
            Pull::Up => Value::new(v.width, v.error, 0, v.value | v.unknown),
            Pull::Down => Value::new(v.width, v.error, 0, v.value),
            Pull::None => v,
        };
        if drive != self.get(p) {
            self.set(p, drive, 1);
        }
    }

    fn eval(&mut self, c: usize) {
        let nl = self.nl;
        let cell = &nl.cells[c];
        let p = cell.ports as usize;
        let kind = match &cell.kind {
            CellKind::Std(k) => k,
            CellKind::LinkIn { pull, width, has_outputs, .. } => {
                if *has_outputs {
                    self.wheel.mark(1 << self.noise_shift);
                }
                let mut v = self.get(p);
                if v.width == 0 {
                    v = Value::unknown(*width);
                }
                let creating = self.level < cell.depth as usize;
                if creating && matches!(self.state[c], State::Pin(old) if old == v) {
                    return;
                }
                self.state[c] = State::Pin(v);
                self.eval_pin(c, p + 1, *pull);
                return;
            }
            CellKind::LinkOut => {
                let v = self.get(p);
                self.set(p + 1, v, 1);
                return;
            }
        };
        let delay = gate_delay(kind);
        match kind {
            Kind::Inert
            | Kind::Splitter(_)
            | Kind::Tunnel(_)
            | Kind::PullResistor(_)
            | Kind::Subcircuit(_)
            | Kind::Pin { output: true, .. } => {}
            Kind::Pin { pull, .. } => self.eval_pin(c, p, *pull),
            Kind::Clock(cfg) => {
                let State::Clock(s) = &mut self.state[c] else { unreachable!() };
                let v = *s.get_or_insert_with(|| clock_level(cfg, self.ticks));
                if v != self.get(p) {
                    self.set(p, v, 1);
                }
            }
            Kind::Drive(v) => self.set(p, *v, 1),

            Kind::Gate { op, invert, negated, out, width } => {
                let end = nl.cells.get(c + 1).map_or(nl.port_net.len(), |n| n.ports as usize);
                let mut v = self.gate(*op, *negated, *width, p + 1, end);
                if *invert {
                    v = v.not();
                }
                self.set(p, pull_output(v, *out), 1);
            }
            Kind::Buffer { invert, out, width, strict } => {
                let mut v = self.get(p + 1);
                if *invert {
                    v = v.not();
                }
                // Clean values skip the output mode in strict projects.
                if !*strict {
                    v = pull_output(v, *out);
                } else if !(v.width == *width && v.is_fully_defined()) {
                    v = pull_output(Value::new(*width, v.error | v.unknown | !mask(v.width), 0, v.value), *out);
                }
                self.set(p, v, 1);
            }
            Kind::Controlled { invert, width, strict } => {
                let v = self.get(p + 1);
                let out = match self.get(p + 2) {
                    Value::TRUE if *invert => v.not(),
                    Value::TRUE => v,
                    Value::ERROR => Value::error(*width),
                    c if *strict && c != Value::FALSE => Value::error(*width),
                    _ => Value::unknown(*width),
                };
                self.set(p, out, 1);
            }
            Kind::Transistor { p_type, width } => {
                let (v, gate) = (self.get(p + 1), self.get(p + 2));
                let out = if !gate.is_fully_defined() {
                    poisoned(v, *width)
                } else if (gate == Value::TRUE) == *p_type {
                    Value::unknown(*width)
                } else {
                    // A P channel passes ones only, an N channel zeros only.
                    let weak = if *p_type { !v.value } else { v.value } & !v.unknown & !v.error;
                    Value::new(v.width, v.error, v.unknown | weak, v.value)
                };
                self.set(p, out, 1);
            }
            Kind::TransmissionGate { width } => {
                let (v, g0, g1) = (self.get(p + 1), self.get(p + 2), self.get(p + 3));
                let out = if g0.is_fully_defined() && g1.is_fully_defined() && g0 != g1 {
                    if g0 == Value::TRUE {
                        Value::unknown(*width)
                    } else {
                        v
                    }
                } else {
                    poisoned(v, *width)
                };
                self.set(p, out, 1);
            }
            Kind::BitExtender { out, ext } => {
                let v = self.get(p + 1);
                let fill = match ext {
                    Extend::Zero => Value::FALSE,
                    Extend::One => Value::TRUE,
                    Extend::Sign => v.get(v.width.wrapping_sub(1)),
                    Extend::Input => match self.get(p + 2) {
                        e if e.width == 1 => e,
                        _ => Value::ERROR,
                    },
                };
                self.set(p, v.extend(*out, fill), 1);
            }

            Kind::Mux { sel, enable, disabled_zero, width } => {
                let n = 1usize << sel;
                let en = if *enable { self.get(p + n + 1) } else { Value::TRUE };
                let out = match self.select(en, p + n, *disabled_zero, *width) {
                    Ok(i) => self.get(p + i),
                    Err(v) => v,
                };
                self.set(p + n + 1 + usize::from(*enable), out, delay);
            }
            Kind::Demux { sel, enable, disabled_zero, tristate, width, data } => {
                let n = 1usize << sel;
                let en = if *enable { self.get(p + n + 1) } else { Value::TRUE };
                let (chosen, special, others) = match self.select(en, p + n, *disabled_zero, *width) {
                    Ok(i) => {
                        let v = if *data { self.get(p + n + 1 + usize::from(*enable)) } else { Value::TRUE };
                        (i, v, if *tristate { Value::unknown(*width) } else { Value::known(*width, 0) })
                    }
                    Err(v) => (n, v, v),
                };
                for i in 0..n {
                    self.set(p + i, if i == chosen { special } else { others }, delay);
                }
            }
            Kind::PriorityEncoder { sel, disabled_zero } => {
                let n = 1usize << sel;
                let enabled = self.get(p + n + 1) != Value::FALSE;
                let found = if enabled { (0..n).rev().find(|&i| self.get(p + i) == Value::TRUE) } else { None };
                let out = match found {
                    Some(i) => Value::known(*sel, i as u64),
                    None if enabled || !disabled_zero => Value::unknown(*sel),
                    None => Value::known(*sel, 0),
                };
                self.set(p + n, out, delay);
                self.set(p + n + 2, Value::bit(enabled && found.is_none()), delay);
                self.set(p + n + 3, Value::bit(found.is_some()), delay);
            }
            Kind::BitSelector { group } => {
                let (v, sel) = (self.get(p + 1), self.get(p + 2));
                let out = if !sel.is_fully_defined() {
                    Value::unknown(*group)
                } else {
                    let s = sel.value as u32 * group;
                    if s >= v.width {
                        Value::known(*group, 0)
                    } else {
                        Value::new(*group, v.error >> s, v.unknown >> s, v.value >> s)
                    }
                };
                self.set(p, out, delay);
            }

            Kind::Adder { width } => {
                let (sum, carry) = add(*width, self.get(p), self.get(p + 1), self.get(p + 3));
                self.set(p + 2, sum, delay);
                self.set(p + 4, carry, delay);
            }
            Kind::Subtractor { width } => {
                let borrow = floating_as_zero(self.get(p + 3));
                let (sum, carry) = add(*width, self.get(p), self.get(p + 1).not(), borrow.not());
                self.set(p + 2, sum, delay);
                self.set(p + 4, carry.not(), delay);
            }
            Kind::Multiplier { width, unsigned_a, unsigned_b } => {
                let (lo, hi) =
                    multiply(*width, self.get(p), self.get(p + 1), self.get(p + 3), *unsigned_a, *unsigned_b);
                self.set(p + 2, lo, delay);
                self.set(p + 4, hi, delay);
            }
            Kind::Divider { width, unsigned } => {
                let (q, r) = divide(*width, self.get(p), self.get(p + 1), self.get(p + 3), *unsigned);
                self.set(p + 2, q, delay);
                self.set(p + 4, r, delay);
            }
            Kind::Negator { .. } => {
                let v = self.get(p);
                let out = if v.is_fully_defined() {
                    Value::known(v.width, v.value.wrapping_neg())
                } else {
                    let (mut bits, rest) = negate_low_bits(v);
                    for b in &mut bits[rest..] {
                        if !b.is_error() && !b.is_unknown() {
                            *b = b.not();
                        }
                    }
                    Value::from_bits(&bits)
                };
                self.set(p + 1, out, delay);
            }
            Kind::Absolute { .. } => {
                let v = self.get(p);
                let (out, overflow) = if v.is_fully_defined() {
                    let r = Value::known(v.width, v.to_i64().wrapping_abs() as u64);
                    (r, Value::bit(r.to_i64() < 0))
                } else {
                    (Value::from_bits(&negate_low_bits(v).0), Value::ERROR)
                };
                self.set(p + 1, out, delay);
                self.set(p + 2, overflow, delay);
            }
            Kind::MinMax { width, unsigned } => {
                let (a, b) = (self.get(p), self.get(p + 1));
                let (min, max) = if !(a.is_fully_defined() && b.is_fully_defined()) {
                    (Value::error(*width), Value::error(*width))
                } else if if *unsigned { a.value <= b.value } else { a.to_i64() <= b.to_i64() } {
                    (a, b)
                } else {
                    (b, a)
                };
                self.set(p + 2, min, delay);
                self.set(p + 3, max, delay);
            }
            Kind::Comparator { unsigned, .. } => {
                let (gt, eq, lt) = compare(self.get(p), self.get(p + 1), *unsigned);
                self.set(p + 2, gt, delay);
                self.set(p + 3, eq, delay);
                self.set(p + 4, lt, delay);
            }
            Kind::Shifter { width, shift } => {
                let (v, by) = (self.get(p), self.get(p + 1));
                let out = if by.is_fully_defined() && v.width == *width {
                    let f = |x| shift_plane(x, by.value as u32, *width, *shift);
                    Value::new(*width, f(v.error), f(v.unknown), f(v.value))
                } else {
                    Value::error(*width)
                };
                self.set(p + 2, out, delay);
            }
            Kind::BitAdder { inputs, out } => {
                let (mut ones, mut maybe) = (0u32, 0u32);
                for i in 1..=*inputs as usize {
                    let v = self.get(p + i);
                    ones += v.value.count_ones();
                    maybe += (v.value | v.unknown | v.error).count_ones();
                }
                let unsure = (ones + 1..=maybe).fold(0, |m, i| m | (ones ^ i));
                self.set(p, Value::new(*out, unsure as u64, 0, ones as u64), delay);
            }
            Kind::BitFinder { high, want, out } => {
                let v = self.get(p + 2);
                let skip = if *want { !(v.value | v.unknown | v.error) } else { v.value };
                let stop = !skip & mask(v.width);
                let (present, index) = if stop == 0 {
                    (Value::FALSE, Value::known(*out, 0))
                } else {
                    let i = if *high { 63 - stop.leading_zeros() } else { stop.trailing_zeros() };
                    if v.get(i) == Value::bit(*want) {
                        (Value::TRUE, Value::known(*out, i as u64))
                    } else {
                        (Value::ERROR, Value::error(*out))
                    }
                };
                self.set(p, present, delay);
                self.set(p + 1, index, delay);
            }

            Kind::FlipFlop { kind, trigger } => {
                let n = if matches!(kind, FlipFlop::JK | FlipFlop::SR) { 2 } else { 1 };
                let (a, b) = (self.get(p), self.get(p + n - 1));
                let (clk, clear, preset) = (self.get(p + n), self.get(p + n + 3), self.get(p + n + 4));
                let State::Latch { last, value } = &mut self.state[c] else { unreachable!() };
                let triggered = clocked(last, clk, *trigger);
                if clear == Value::TRUE {
                    *value = Value::FALSE;
                } else if preset == Value::TRUE {
                    *value = Value::TRUE;
                } else if triggered {
                    let new = flip_flop_next(*kind, a, b, *value);
                    if new.is_fully_defined() {
                        *value = new;
                    }
                }
                let v = *value;
                self.set(p + n + 1, v, delay);
                self.set(p + n + 2, v.not(), delay);
            }
            Kind::Register { width, trigger } => {
                let (d, clk, clear, en) = (self.get(p + 1), self.get(p + 2), self.get(p + 3), self.get(p + 4));
                let State::Latch { last, value } = &mut self.state[c] else { unreachable!() };
                let triggered = clocked(last, clk, *trigger);
                if clear == Value::TRUE {
                    *value = Value::known(*width, 0);
                } else if triggered && en != Value::FALSE {
                    *value = d;
                }
                let v = *value;
                self.set(p, v, delay);
            }
            Kind::Counter { width, trigger, max, goal } => {
                let [load_value, clk, clear, load, up, en] = [1, 2, 3, 4, 5, 6].map(|i| self.get(p + i));
                let State::Latch { last, value } = &mut self.state[c] else { unreachable!() };
                let triggered = clocked(last, clk, *trigger);
                let mut carry = false;
                if clear == Value::TRUE {
                    *value = Value::known(*width, 0);
                } else {
                    let up = up != Value::FALSE;
                    let end = if up { *max as i128 } else { 0 };
                    let old = value.to_u64() as i128;
                    let loaded = {
                        let v = load_value.to_u64();
                        (if v > *max { v & max } else { v }) as i128
                    };
                    let next = if up { old + 1 } else { old - 1 };
                    let new = if !triggered {
                        old
                    } else if load == Value::TRUE {
                        loaded
                    } else if en == Value::FALSE {
                        old
                    } else if old != end {
                        next
                    } else {
                        match goal {
                            Goal::Wrap => {
                                if up {
                                    0
                                } else {
                                    *max as i128
                                }
                            }
                            Goal::Stay => old,
                            Goal::Continue => next,
                            Goal::Load => loaded,
                        }
                    };
                    *value = Value::known(*width, new as u64);
                    carry = new == end;
                }
                let v = *value;
                self.set(p, v, delay);
                self.set(p + 7, Value::bit(carry), delay);
            }
            Kind::ShiftRegister { width, trigger, len, parallel, taps } => {
                let (serial, shift, clk, clear) = (self.get(p), self.get(p + 1), self.get(p + 2), self.get(p + 3));
                let len = *len as usize;
                let load = *parallel && self.get(p + 5) == Value::TRUE;
                let State::Shift { last, pos, stages } = &mut self.state[c] else { unreachable!() };
                let triggered = clocked(last, clk, *trigger);
                if clear == Value::TRUE {
                    stages.fill(Value::known(*width, 0));
                    *pos = 0;
                } else if triggered && load {
                    for (k, s) in stages.iter_mut().enumerate() {
                        *s = self.val[nl.port_net[p + 6 + 2 * (len - 1 - k)] as usize];
                    }
                    *pos = 0;
                } else if triggered && shift != Value::FALSE {
                    stages[*pos] = serial;
                    *pos = (*pos + 1) % len;
                }
                let first = *pos;
                let out = stages[first];
                self.set(p + 4, out, delay);
                if *parallel {
                    for i in 0..*taps as usize {
                        let State::Shift { stages, .. } = &self.state[c] else { unreachable!() };
                        let v = stages[(first + len - 1 - i) % len];
                        self.set(p + 7 + 2 * i, v, delay);
                    }
                }
            }
            Kind::Random { width, trigger, seed: cfg } => {
                let (clk, next, reset) = (self.get(p + 1), self.get(p + 2), self.get(p + 3));
                let State::Random { last, last_reset, seed, gen } = &mut self.state[c] else { unreachable!() };
                let triggered = clocked(last, clk, *trigger);
                if *last_reset == Value::FALSE && reset == Value::TRUE {
                    *seed = random_seed(*cfg);
                }
                *last_reset = reset;
                if reset == Value::TRUE {
                    *gen = Xoshiro::new(*seed);
                } else if triggered && next != Value::FALSE {
                    gen.step();
                }
                let v = Value::known(*width, gen.current());
                self.set(p, v, delay);
            }
            Kind::Ram(cfg) => self.eval_ram(c, p, cfg, delay),
            Kind::Ttl { chip, power } => {
                let end = nl.cells.get(c + 1).map_or(nl.port_net.len(), |n| n.ports as usize);
                let mut i = [Value::default(); ttl::MAX_PORTS];
                let i = &mut i[..end - p];
                i.iter_mut().zip(p..).for_each(|(v, port)| *v = self.get(port));
                let powered = !power || (i[i.len() - 2] == Value::FALSE && i[i.len() - 1] == Value::TRUE);
                let State::Ttl(mem) = &mut self.state[c] else { unreachable!() };
                let out = ttl::eval(chip, powered, mem, i);
                for (port, v, delay) in out.iter() {
                    if *power {
                        // Without power the delay is different, so events can
                        // overtake each other and none may be left out.
                        let slot = nl.port_slot[p + port];
                        if slot != NONE && self.scheduled[slot as usize] != NEVER {
                            self.scheduled[slot as usize] = ANY;
                        }
                    }
                    self.set(p + port, v, delay);
                }
            }
            Kind::Rom(cfg) => {
                let addr = self.get(p);
                for i in 0..cfg.lines {
                    let v = if addr.is_error() {
                        Value::error(cfg.width)
                    } else if !addr.is_fully_defined() {
                        Value::unknown(cfg.width)
                    } else if addr.value % cfg.lines as u64 != 0 && !cfg.misaligned {
                        Value::error(cfg.width)
                    } else {
                        let State::Rom(over) = &self.state[c] else { unreachable!() };
                        let words = over.as_ref().unwrap_or(&cfg.words);
                        let a = addr.value as usize + i;
                        Value::known(cfg.width, words.get(a).copied().unwrap_or(0))
                    };
                    self.set(p + 1 + i, v, delay);
                }
            }
        }
    }

    /// Which data port a plexer uses, or the value of all outputs if none.
    fn select(&self, enable: Value, sel: usize, disabled_zero: bool, width: u32) -> Result<usize, Value> {
        if enable == Value::FALSE {
            return Err(if disabled_zero { Value::known(width, 0) } else { Value::unknown(width) });
        }
        if enable == Value::ERROR {
            return Err(Value::error(width));
        }
        let s = self.get(sel);
        if s.is_fully_defined() {
            Ok(s.value as usize)
        } else if s.is_error() {
            Err(Value::error(width))
        } else {
            Err(Value::unknown(width))
        }
    }

    #[inline]
    fn gate(&self, op: GateOp, negated: u64, width: u32, from: usize, to: usize) -> Value {
        let input = |i: usize| {
            let v = self.get(from + i);
            if negated >> i & 1 != 0 {
                v.not()
            } else {
                v
            }
        };
        let n = to - from;
        let first = input(0);
        match op {
            GateOp::And => (1..n).fold(first, |a, i| a.and(input(i))),
            GateOp::Or => (1..n).fold(first, |a, i| a.or(input(i))),
            GateOp::Xor => (1..n).fold(first, |a, i| a.xor(input(i))),
            GateOp::One => {
                let (mut bad, mut any, mut many) = (0, 0, 0);
                for i in 0..n {
                    let v = input(i);
                    bad |= v.error | v.unknown | !mask(v.width);
                    many |= any & v.value;
                    any |= v.value;
                }
                let _ = width;
                Value::new(first.width, bad, 0, any & !many)
            }
        }
    }

    fn eval_ram(&mut self, c: usize, p: usize, cfg: &RamCfg, delay: u32) {
        let width = cfg.width;
        let outputs = p + cfg.data_out;
        if cfg.clr.is_some_and(|i| self.get(p + i) == Value::TRUE) {
            let State::Ram { words, written, .. } = &mut self.state[c] else { unreachable!() };
            if std::mem::take(written) {
                words.fill(0);
            }
            let v = if cfg.separate { Value::known(width, 0) } else { Value::unknown(width) };
            for i in 0..cfg.lines {
                self.set(outputs + i, v, delay);
            }
            return;
        }
        let addr = self.get(p);
        let good = addr.is_fully_defined();
        let at = addr.value as usize;
        let we = self.get(p + cfg.we);
        let clk = cfg.clk.map(|i| self.get(p + i));
        let oe = cfg.oe.map(|i| self.get(p + i));
        let output_off = oe == Some(Value::FALSE);

        if cfg.line_enables {
            let aligned = at % cfg.lines == 0 || cfg.misaligned;
            let triggered = {
                let State::Ram { last, .. } = &mut self.state[c] else { unreachable!() };
                clocked(last, clk.unwrap(), cfg.trigger)
            };
            if triggered && we == Value::TRUE && good && aligned {
                for i in 0..cfg.lines {
                    if cfg.lines == 1 || self.get(p + cfg.le + i) == Value::TRUE {
                        let d = self.get(p + cfg.data_in + i).to_u64();
                        self.store(c, at + i, d, width);
                    }
                }
            }
            let enabled = cfg.separate || !output_off;
            for i in 0..cfg.lines {
                let v = if enabled && good && aligned {
                    Value::known(width, self.word(c, at + i))
                } else if enabled && (addr.is_error() || good) {
                    Value::error(width)
                } else {
                    Value::unknown(width)
                };
                self.set(outputs + i, v, delay);
            }
            return;
        }

        let level = matches!(cfg.trigger, Trigger::High | Trigger::Low);
        let edge = clk.is_some_and(|clk| {
            let State::Ram { last, .. } = &mut self.state[c] else { unreachable!() };
            clocked(last, clk, cfg.trigger)
        });
        let write = match cfg.trigger {
            Trigger::High => we == Value::TRUE,
            Trigger::Low => we == Value::FALSE,
            _ => edge && we == Value::TRUE,
        };
        let old = if good { self.word(c, at) } else { 0 };
        let mut new = old;
        if good && write {
            let d = self.get(p + cfg.data_in).to_u64();
            if cfg.n_be == 0 {
                new = d;
            } else {
                for i in 0..cfg.n_be {
                    if self.get(p + cfg.be + i) == Value::TRUE {
                        let m = 0xff << (8 * i);
                        new = (new & !m) | (d & m);
                    }
                }
            }
            self.store(c, at, new, width);
        }
        let out = if output_off {
            if cfg.separate && !cfg.controlled {
                return;
            }
            Value::unknown(width)
        } else if addr.is_error() {
            Value::error(width)
        } else if !good {
            Value::unknown(width)
        } else if level || cfg.async_read || (edge && cfg.read_after_write) {
            Value::known(width, new)
        } else if edge {
            Value::known(width, old)
        } else {
            return;
        };
        self.set(outputs, out, delay);
    }

    fn word(&self, c: usize, at: usize) -> u64 {
        let State::Ram { words, .. } = &self.state[c] else { unreachable!() };
        words.get(at).copied().unwrap_or(0)
    }

    fn store(&mut self, c: usize, at: usize, v: u64, width: u32) {
        let State::Ram { words, written, .. } = &mut self.state[c] else { unreachable!() };
        if let Some(w) = words.get_mut(at) {
            *w = v & mask(width);
            *written = true;
        }
    }
}

fn clock_level(cfg: &ClockCfg, ticks: i32) -> Value {
    let cycle = cfg.high as i64 + cfg.low as i64;
    Value::bit((ticks as i64 + cfg.phase as i64) % cycle >= cfg.low as i64)
}

fn pull_output(v: Value, out: OutMode) -> Value {
    match out {
        OutMode::Both => v,
        OutMode::LowOnly => Value::new(v.width, v.error, v.unknown | v.value, 0),
        OutMode::HighOnly => Value::new(v.width, v.error, !v.value, v.value),
    }
}

/// Output of a pass transistor whose gate is not a clean 0 or 1.
fn poisoned(v: Value, width: u32) -> Value {
    if v.is_fully_defined() {
        Value::error(width)
    } else {
        Value::new(v.width, !v.unknown, v.unknown, 0)
    }
}

fn floating_as_zero(v: Value) -> Value {
    if v == Value::UNKNOWN || v.width == 0 {
        Value::FALSE
    } else {
        v
    }
}

fn add(w: u32, a: Value, b: Value, carry: Value) -> (Value, Value) {
    let mut carry = floating_as_zero(carry);
    if a.is_fully_defined() && b.is_fully_defined() && carry.is_fully_defined() {
        let sum = a.value as u128 + b.value as u128 + carry.value as u128;
        return (Value::known(w, sum as u64), Value::bit(sum >> w & 1 != 0));
    }
    let mut bits = vec![Value::UNKNOWN; w as usize];
    for (i, out) in bits.iter_mut().enumerate() {
        if carry.is_fully_defined() {
            let (x, y) = (a.get(i as u32), b.get(i as u32));
            if x.is_error() || y.is_error() {
                carry = Value::ERROR;
            } else if x.is_unknown() || y.is_unknown() {
                carry = Value::UNKNOWN;
            } else {
                let sum = x.value + y.value + carry.value;
                *out = Value::bit(sum & 1 != 0);
                carry = Value::bit(sum >= 2);
                continue;
            }
        }
        *out = carry;
    }
    (Value::from_bits(&bits), carry)
}

fn wide(v: Value, unsigned: bool) -> i128 {
    if unsigned {
        v.value as i128
    } else {
        Value::known(v.width, v.value).to_i64() as i128
    }
}

fn multiply(w: u32, a: Value, b: Value, c: Value, unsigned_a: bool, unsigned_b: bool) -> (Value, Value) {
    let c = if c.is_unknown() { Value::known(w, 0) } else { c };
    let both = unsigned_a && unsigned_b;
    let r = wide(a, unsigned_a).wrapping_mul(wide(b, unsigned_b)).wrapping_add(wide(c, both));
    if a.is_fully_defined() && b.is_fully_defined() && c.is_fully_defined() {
        let high = if both { (r as u128 >> w) as u64 } else { (r >> w) as u64 };
        return (Value::known(w, r as u64), Value::known(w, high));
    }
    let first = |plane: u64, v: Value| plane.trailing_zeros().min(v.width);
    let known = [a, b, c].map(|v| first(v.unknown | v.error, v)).into_iter().min().unwrap();
    let error = [a, b, c].map(|v| first(v.error, v)).into_iter().min().unwrap();
    let bits: Vec<Value> = (0..w)
        .map(|i| {
            if i < known {
                // The original tests bit i with a 32-bit shift.
                let m = 1i32.wrapping_shl(i) as i64 as u64;
                Value::bit(r as u64 & m != 0)
            } else if i < error {
                Value::UNKNOWN
            } else {
                Value::ERROR
            }
        })
        .collect();
    (Value::from_bits(&bits), if error < w { Value::error(w) } else { Value::unknown(w) })
}

fn divide(w: u32, a: Value, b: Value, upper: Value, unsigned: bool) -> (Value, Value) {
    let has_upper = !upper.is_unknown();
    if !(a.is_fully_defined() && b.is_fully_defined() && (!has_upper || upper.is_fully_defined())) {
        let v = if a.is_error() || b.is_error() || (has_upper && upper.is_error()) {
            Value::error(w)
        } else {
            Value::unknown(w)
        };
        return (v, v);
    }
    let den = match wide(b, unsigned) {
        0 => 1,
        d => d,
    };
    let num = if has_upper { wide(upper, unsigned) << w | a.value as i128 } else { wide(a, unsigned) };
    let (q, r) = if unsigned {
        ((num as u128 / den as u128) as u64, (num as u128 % den as u128) as u64)
    } else {
        (num.wrapping_div(den) as u64, num.wrapping_rem(den) as u64)
    };
    (Value::known(w, q), Value::known(w, r))
}

/// The part of two's complement negation up to and including the lowest 1,
/// for a value with undefined bits. Returns the bits and where it stopped.
fn negate_low_bits(v: Value) -> (Vec<Value>, usize) {
    let mut bits = v.bits();
    let mut fill = Value::FALSE;
    for i in 0..bits.len() {
        match bits[i] {
            Value::FALSE => bits[i] = fill,
            Value::TRUE => {
                if fill != Value::FALSE {
                    bits[i] = fill;
                }
                return (bits, i + 1);
            }
            Value::ERROR => fill = Value::ERROR,
            _ if fill == Value::FALSE => fill = bits[i],
            _ => bits[i] = fill,
        }
    }
    let n = bits.len();
    (bits, n)
}

fn compare(a: Value, b: Value, unsigned: bool) -> (Value, Value, Value) {
    let order = |lt, eq, gt| (Value::bit(gt), Value::bit(eq), Value::bit(lt));
    if a.width == b.width && a.is_fully_defined() && b.is_fully_defined() {
        return if unsigned {
            order(a.value < b.value, a.value == b.value, a.value > b.value)
        } else {
            order(a.to_i64() < b.to_i64(), a.value == b.value, a.to_i64() > b.to_i64())
        };
    }
    for i in (0..a.width.max(b.width)).rev() {
        let (mut x, mut y) = (a.get(i), b.get(i));
        if i + 1 == a.width && x != y && !unsigned {
            std::mem::swap(&mut x, &mut y);
        }
        if x.is_error() || y.is_error() {
            return (Value::ERROR, Value::ERROR, Value::ERROR);
        } else if x.is_unknown() || y.is_unknown() {
            return (Value::UNKNOWN, Value::UNKNOWN, Value::UNKNOWN);
        } else if x != y {
            return order(y == Value::TRUE, false, x == Value::TRUE);
        }
    }
    order(false, true, false)
}

/// Shifts one bit plane of a value; undefined bits move like defined ones.
fn shift_plane(x: u64, d: u32, w: u32, shift: Shift) -> u64 {
    let roll = if d >= w { d - w } else { d };
    match shift {
        Shift::LogicalLeft => x.checked_shl(d).unwrap_or(0),
        Shift::LogicalRight => x.checked_shr(d).unwrap_or(0),
        Shift::ArithmeticRight => (((x << (64 - w)) as i64) >> (64 - w + d.min(w - 1))) as u64,
        Shift::RollLeft => x << roll | x.checked_shr(w - roll).unwrap_or(0),
        Shift::RollRight => x >> roll | x.checked_shl(w - roll).unwrap_or(0),
    }
}

fn flip_flop_next(kind: FlipFlop, a: Value, b: Value, current: Value) -> Value {
    let (f, t) = (Value::FALSE, Value::TRUE);
    match kind {
        FlipFlop::D => a,
        FlipFlop::T if a == t => current.not(),
        FlipFlop::T => current,
        _ if a == f && b == f => current,
        _ if a == f && b == t => f,
        _ if a == t && b == f => t,
        FlipFlop::JK if a == t && b == t => current.not(),
        _ => Value::UNKNOWN,
    }
}
