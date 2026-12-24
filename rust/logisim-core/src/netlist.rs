//! Turns a project into one flat, integer-indexed netlist.
//!
//! The original keeps hash maps from grid locations to wire bundles and a tree
//! of circuit states. Here every circuit is analysed once, and each instance of
//! it contributes a copy with shifted net numbers.

use crate::circ::{Appearance, Project, RawCircuit};
use crate::component::{build, Component, Dir, Kind, Port, Pull};
use crate::geom::{loc, Facing, Loc};
use crate::value::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const NONE: u32 = u32::MAX;

/// A part of a net's bits that another net (or other bits of the same net) is
/// joined to through splitters.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub net: u32,
    /// Bit `i + shift` of `net` is joined to bit `i` of this net.
    pub shift: i32,
    pub mask: u64,
}

/// Bits that get a value when nothing drives them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pulls {
    pub up: u64,
    pub down: u64,
    pub error: u64,
}

impl Pulls {
    fn any(&self) -> bool {
        (self.up | self.down | self.error) != 0
    }
    #[inline]
    pub fn apply(&self, v: Value) -> Value {
        let u = v.unknown;
        Value {
            error: v.error | (u & self.error),
            unknown: u & !(self.up | self.down | self.error),
            value: v.value | (u & self.up),
            width: v.width,
        }
    }
}

struct LocalNet {
    /// 0: no known width, or only inputs without any wire (which then read as
    /// "nothing", not as floating); `None`: conflicting widths.
    width: Option<u32>,
    pulls: Pulls,
    segments: Vec<Segment>,
}

/// One circuit after connectivity analysis.
struct Circuit {
    comps: Vec<Component>,
    nets: Vec<LocalNet>,
    /// Per component and port: the net, and whether anything else is there.
    port_net: Vec<Vec<(u32, bool)>>,
    /// Child circuit's pin component per port of a subcircuit instance.
    port_pin: HashMap<usize, Vec<usize>>,
}

struct UnionFind(Vec<u32>);

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind((0..n as u32).collect())
    }
    fn find(&mut self, mut x: u32) -> u32 {
        while self.0[x as usize] != x {
            let up = self.0[self.0[x as usize] as usize];
            self.0[x as usize] = up;
            x = up;
        }
        x
    }
    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a as usize] = b;
    }
}

/// Joins collinear wires the way the editor's wire repair does when a file is
/// loaded: touching wires with nothing else at the joint, and overlapping ones.
fn merge_wires(wires: &[(Loc, Loc)], comps: &[Component]) -> Vec<(Loc, Loc)> {
    let vertical = |w: &(Loc, Loc)| w.0.x == w.1.x;
    let mut wires: Vec<(Loc, Loc)> = {
        let mut seen = HashSet::new();
        wires.iter().filter(|w| seen.insert(**w)).copied().collect()
    };
    let mut at: HashMap<Loc, (Vec<usize>, usize)> = HashMap::new();
    for (i, w) in wires.iter().enumerate() {
        at.entry(w.0).or_default().0.push(i);
        at.entry(w.1).or_default().0.push(i);
    }
    for c in comps {
        for i in 0..c.ports.len() {
            at.entry(c.port_loc(i)).or_default().1 += 1;
        }
    }
    let mut uf = UnionFind::new(wires.len());
    for (ws, others) in at.values() {
        if *others == 0 && ws.len() == 2 && vertical(&wires[ws[0]]) == vertical(&wires[ws[1]]) {
            uf.join(ws[0] as u32, ws[1] as u32);
        }
    }
    let mut spans: BTreeMap<u32, (Loc, Loc)> = BTreeMap::new();
    for i in 0..wires.len() {
        let w = wires[i];
        spans.entry(uf.find(i as u32)).and_modify(|s| *s = (s.0.min(w.0), s.1.max(w.1))).or_insert(w);
    }
    wires = spans.into_values().collect();
    wires.sort_by_key(|w| (vertical(w), if vertical(w) { w.0.x } else { w.0.y }, *w));
    wires.dedup();

    // Overlapping wires become one, but it is cut wherever something else ends.
    // Such a cut also connects a wire that merely crosses there.
    let mut ends_at: HashMap<Loc, usize> = HashMap::new();
    let component_ends = comps.iter().flat_map(|c| (0..c.ports.len()).map(|i| c.port_loc(i)));
    for l in wires.iter().flat_map(|w| [w.0, w.1]).chain(component_ends) {
        *ends_at.entry(l).or_default() += 1;
    }
    let mut out = vec![];
    let mut i = 0;
    while i < wires.len() {
        let (from, mut to) = wires[i];
        let first = i;
        i += 1;
        while i < wires.len()
            && vertical(&wires[i]) == vertical(&wires[first])
            && (if from.x == to.x { wires[i].0.x == from.x } else { wires[i].0.y == from.y })
            && wires[i].0 < to
        {
            to = to.max(wires[i].1);
            i += 1;
        }
        if i - first == 1 {
            out.push((from, to));
            continue;
        }
        let mut own: HashMap<Loc, usize> = HashMap::new();
        for l in wires[first..i].iter().flat_map(|w| [w.0, w.1]) {
            *own.entry(l).or_default() += 1;
        }
        let mut at = from;
        let mut cuts: Vec<Loc> = own.iter().filter(|(l, n)| ends_at[*l] > **n).map(|(l, _)| *l).collect();
        let step = if from.x == to.x { loc(0, 5) } else { loc(5, 0) };
        let mut l = from;
        while l != to {
            if ends_at.contains_key(&l) && !own.contains_key(&l) {
                cuts.push(l);
            }
            l = loc(l.x + step.x, l.y + step.y);
        }
        cuts.push(to);
        cuts.sort();
        for c in cuts {
            if c > at {
                out.push((at, c));
                at = c;
            }
        }
    }
    out
}

/// Port positions of an instance of `c`, with the index of the pin component.
/// Sorted by position, which is also the order of the ports.
fn subcircuit_ports(raw: &RawCircuit, comps: &[Component], facing: Facing) -> Vec<(Loc, usize)> {
    struct P<'a> {
        i: usize,
        loc: Loc,
        facing: Facing,
        output: bool,
        label: &'a str,
    }
    let pins: Vec<P> = comps
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c.kind {
            Kind::Pin { output, .. } => Some(P { i, loc: c.loc, facing: c.facing, output, label: &c.label }),
            _ => None,
        })
        .collect();
    let by_y = |v: &mut Vec<&P>| v.sort_by_key(|p| (p.loc.y, p.loc.x));
    let mut placed: Vec<(Loc, usize)> = vec![];
    let mut put = |pins: &[&P], x: i32, y: i32, dx: i32, dy: i32| {
        for (k, p) in pins.iter().enumerate() {
            let k = k as i32;
            placed.push((Loc::snapped(x + k * dx, y + k * dy), p.i));
        }
    };
    let mut anchor_facing = Facing::East;
    let anchor;
    match raw.appearance {
        Appearance::Custom => {
            for &(at, pin) in &raw.custom.ports {
                if let Some(p) = pins.iter().find(|p| p.loc == pin) {
                    placed.push((at, p.i));
                }
            }
            let a = raw.custom.anchor.unwrap_or((loc(0, 0), Facing::East));
            anchor = a.0;
            anchor_facing = a.1;
        }
        Appearance::Classic => {
            let side = |f: Facing| {
                let mut v: Vec<&P> = pins.iter().filter(|p| p.facing.reverse() == f).collect();
                if f.vertical() {
                    v.sort_by_key(|p| p.loc);
                } else {
                    by_y(&mut v);
                }
                v
            };
            let (n, s, e, w) = (side(Facing::North), side(Facing::South), side(Facing::East), side(Facing::West));
            let max_v = n.len().max(s.len()) as i32;
            let max_h = e.len().max(w.len()) as i32;
            let offset = |v: &[&P], this: i32, others: i32| {
                let base = match this {
                    0 | 1 if others == 0 => 15,
                    0..=2 => 10,
                    _ if others == 0 => 5,
                    _ => 10,
                };
                base + (this - v.len() as i32) / 2 * 10
            };
            let dimension = |this: i32, others: i32| match this {
                0..=2 => 30,
                _ if others == 0 => 10 * this,
                _ => 10 * this + 10,
            };
            let (on, os) = (offset(&n, max_v, max_h), offset(&s, max_v, max_h));
            let (oe, ow) = (offset(&e, max_h, max_v), offset(&w, max_h, max_v));
            let (width, height) = (dimension(max_v, max_h), dimension(max_h, max_v));
            let (ax, ay) = if !e.is_empty() {
                (width, oe)
            } else if !n.is_empty() {
                (on, 0)
            } else if !w.is_empty() {
                (0, ow)
            } else if !s.is_empty() {
                (os, height)
            } else {
                (0, 0)
            };
            let (x, y) = ((50 + ax) / 10 * 10, (50 + ay) / 10 * 10);
            put(&w, x, y + ow, 0, 10);
            put(&e, x + width, y + oe, 0, 10);
            put(&n, x + on, y, 10, 0);
            put(&s, x + os, y + height, 10, 0);
            anchor = Loc::snapped(x + ax, y + ay);
        }
        Appearance::Evolution | Appearance::Fpga => {
            let evolution = raw.appearance == Appearance::Evolution;
            let mut w: Vec<&P> = pins.iter().filter(|p| !p.output).collect();
            let mut e: Vec<&P> = pins.iter().filter(|p| p.output).collect();
            by_y(&mut w);
            by_y(&mut e);
            let longest = |v: &[&P], f: &dyn Fn(&str) -> i32| v.iter().map(|p| f(p.label)).max().unwrap_or(0);
            let chars = |s: &str| s.encode_utf16().count() as i32;
            let (width, top, pitch) = if evolution {
                let text = if raw.fixed_size {
                    200
                } else {
                    (longest(&w, &chars) * 8 + longest(&e, &chars) * 8 + 35).max(chars(&raw.name) * 8 + 15)
                };
                (text / 10 * 10 + 20, 10, 20)
            } else {
                let text = 25 + longest(&w, &fpga_text_width) + longest(&e, &fpga_text_width);
                (100.max((text + 9) / 10 * 10), 30, 10)
            };
            let (ax, ay) = if !e.is_empty() {
                (width, top)
            } else if !w.is_empty() {
                (0, top)
            } else {
                (0, 0)
            };
            let (x, y) = (50 + (9 - (ax + 9) % 10), 50 + (9 - (ay + 9) % 10));
            put(&w, x, y + top, 0, pitch);
            put(&e, x + width, y + top, 0, pitch);
            anchor = Loc::snapped(x + ax, y + ay);
        }
    }
    let ports: BTreeMap<Loc, usize> = placed
        .into_iter()
        .map(|(l, i)| (loc(l.x - anchor.x, l.y - anchor.y).rotate(anchor_facing, facing), i))
        .collect();
    ports.into_iter().collect()
}

fn fpga_text_width(s: &str) -> i32 {
    #[rustfmt::skip]
    const W: [u8; 95] = [
        3, 4, 5, 8, 6, 10, 9, 3, 4, 4, 5, 8, 3, 4, 3, 3,
        6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 3, 3, 8, 8, 8, 5,
        11, 7, 7, 8, 8, 7, 6, 8, 8, 3, 3, 7, 6, 9, 8, 8,
        7, 8, 7, 7, 5, 8, 7, 9, 6, 7, 6, 4, 3, 4, 8, 5,
        5, 6, 6, 5, 6, 6, 4, 6, 6, 2, 2, 5, 2, 10, 6, 6,
        6, 6, 4, 5, 4, 6, 6, 8, 6, 6, 5, 6, 3, 6, 8,
    ];
    s.encode_utf16().map(|c| if (32..127).contains(&c) { W[c as usize - 32] as i32 } else { 8 }).sum()
}

/// Two components of the same kind and size on top of each other: the later one
/// is moved out of the way when a project is loaded.
fn separate_stacked(comps: &mut Vec<Component>) {
    let key = |c: &Component| {
        let ports: Vec<_> = c.ports.iter().map(|p| (p.at, p.width)).collect();
        let text = if let Kind::Tunnel(label) = &c.kind { label.clone() } else { String::new() };
        (c.name.clone(), c.loc, c.facing as u8, ports, text)
    };
    let mut seen = HashSet::new();
    let (keep, mut stacked): (Vec<_>, Vec<_>) = comps.drain(..).partition(|c| seen.insert(key(c)));
    *comps = keep;
    for c in &mut stacked {
        while !seen.insert(key(c)) {
            c.loc = loc(c.loc.x + 10, c.loc.y + 10);
        }
    }
    comps.append(&mut stacked);
}

/// Labels have to be unique within a circuit, ignoring case, and differ from
/// the names of the circuit and of the components in it. The original clears
/// offending labels while loading.
fn clean_labels(circuit: &str, comps: &mut [Component]) {
    let circuit = circuit.to_uppercase();
    let mut owner: HashMap<String, usize> = HashMap::new();
    for i in 0..comps.len() {
        if !matches!(comps[i].kind, Kind::Tunnel(_)) && !comps[i].label.is_empty() {
            let l = comps[i].label.to_uppercase();
            if l == circuit || owner.contains_key(&l) {
                comps[i].label.clear();
            } else {
                owner.insert(l, i);
            }
        }
        if let Some(k) = owner.remove(&comps[i].name.to_uppercase()) {
            comps[k].label.clear();
        }
    }
}

fn analyse(comps: Vec<Component>, raw_wires: &[(Loc, Loc)], port_pin: HashMap<usize, Vec<usize>>) -> Circuit {
    let mut ids: HashMap<Loc, u32> = HashMap::new();
    let mut width_at: Vec<u32> = vec![];
    let mut ends_at: Vec<u32> = vec![];
    let mut locs: Vec<Loc> = vec![];
    let mut id = |l: Loc, width_at: &mut Vec<u32>, ends_at: &mut Vec<u32>| {
        *ids.entry(l).or_insert_with(|| {
            width_at.push(0);
            ends_at.push(0);
            locs.push(l);
            width_at.len() as u32 - 1
        })
    };
    let wires = merge_wires(raw_wires, &comps);
    let port_id: Vec<Vec<u32>> = comps
        .iter()
        .map(|c| {
            (0..c.ports.len())
                .map(|i| {
                    let k = id(c.port_loc(i), &mut width_at, &mut ends_at);
                    // The first component with a known width decides.
                    if width_at[k as usize] == 0 {
                        width_at[k as usize] = c.ports[i].width;
                    }
                    ends_at[k as usize] += 1;
                    k
                })
                .collect()
        })
        .collect();
    for w in &wires {
        id(w.0, &mut width_at, &mut ends_at);
        id(w.1, &mut width_at, &mut ends_at);
    }
    // Everything with an end somewhere on a wire is connected to it.
    let mut uf = UnionFind::new(locs.len());
    let mut wired = vec![false; locs.len()];
    let mut live = vec![false; locs.len()];
    for (c, p) in comps.iter().zip(&port_id) {
        for (port, &i) in c.ports.iter().zip(p) {
            live[i as usize] |= port.dir != Dir::In;
        }
    }
    let mut rows: HashMap<i32, BTreeMap<i32, u32>> = HashMap::new();
    let mut cols: HashMap<i32, BTreeMap<i32, u32>> = HashMap::new();
    for (i, l) in locs.iter().enumerate() {
        rows.entry(l.y).or_default().insert(l.x, i as u32);
        cols.entry(l.x).or_default().insert(l.y, i as u32);
    }
    for (a, b) in &wires {
        let on = if a.x == b.x { cols[&a.x].range(a.y..=b.y) } else { rows[&a.y].range(a.x..=b.x) };
        let first = ids[a];
        for (_, &i) in on {
            uf.join(i, first);
            wired[i as usize] = true;
            live[i as usize] = true;
        }
    }
    let mut tunnels: HashMap<&str, u32> = HashMap::new();
    for (c, p) in comps.iter().zip(&port_id) {
        if let Kind::Tunnel(label) = &c.kind {
            if !label.is_empty() {
                let first = *tunnels.entry(label).or_insert(p[0]);
                uf.join(p[0], first);
            }
        }
    }

    let mut net_of = vec![NONE; locs.len()];
    let mut nets: Vec<LocalNet> = vec![];
    for i in 0..locs.len() {
        let r = uf.find(i as u32) as usize;
        if net_of[r] == NONE {
            net_of[r] = nets.len() as u32;
            nets.push(LocalNet { width: Some(0), pulls: Pulls::default(), segments: vec![] });
        }
        net_of[i] = net_of[r];
        let set = |n: &mut LocalNet, w: u32| {
            if w != 0 {
                n.width = match n.width {
                    Some(0) => Some(w),
                    Some(x) if x == w => Some(w),
                    _ => None,
                }
            }
        };
        if live[i] {
            set(&mut nets[net_of[i] as usize], width_at[i]);
        }
    }
    let mut pull: Vec<Value> = vec![Value::UNKNOWN; nets.len()];
    for (c, p) in comps.iter().zip(&port_id) {
        match &c.kind {
            Kind::Splitter(_) => {
                for (port, &i) in c.ports.iter().zip(p) {
                    let n = &mut nets[net_of[i as usize] as usize];
                    if port.width != 0 && n.width != Some(port.width) {
                        n.width = if n.width == Some(0) { Some(port.width) } else { None };
                    }
                }
            }
            Kind::PullResistor(v) => {
                let n = net_of[p[0] as usize] as usize;
                pull[n] = pull[n].combine(*v);
            }
            // The blanking pin of a 7447 is pulled up inside the chip.
            Kind::Ttl { chip, .. } if chip.id == 7447 => {
                let n = net_of[p[3] as usize] as usize;
                pull[n] = pull[n].combine(Value::TRUE);
            }
            _ => {}
        }
    }

    // Join single bits across splitters.
    let mut base = vec![0u32; nets.len() + 1];
    for (i, n) in nets.iter().enumerate() {
        base[i + 1] = base[i] + n.width.unwrap_or(0);
    }
    let mut bits = UnionFind::new(base[nets.len()] as usize);
    for (c, p) in comps.iter().zip(&port_id) {
        let Kind::Splitter(s) = &c.kind else { continue };
        let net = |end: usize| net_of[p[end] as usize] as usize;
        let from = net(0);
        for (i, &(end, thread)) in s.bits.iter().enumerate() {
            if end == 0 {
                continue;
            }
            let to = net(end as usize);
            let fits = |n: usize, bit: u32| bit < nets[n].width.unwrap_or(0);
            if fits(from, i as u32) && fits(to, thread) {
                bits.join(base[from] + i as u32, base[to] + thread);
            }
        }
    }
    let mut members: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    for n in 0..nets.len() {
        for b in 0..nets[n].width.unwrap_or(0) {
            members.entry(bits.find(base[n] + b)).or_default().push((n as u32, b));
        }
    }
    let mut segs: Vec<BTreeMap<(u32, i32), u64>> = vec![BTreeMap::new(); nets.len()];
    for m in members.values() {
        let (mut up, mut down, mut error) = (false, false, false);
        for &(n, _) in m {
            match pull[n as usize] {
                Value::TRUE => up = true,
                Value::FALSE => down = true,
                Value::ERROR => error = true,
                _ => {}
            }
        }
        if up && down {
            (up, down, error) = (false, false, true);
        }
        for &(n, b) in m {
            let pulls = &mut nets[n as usize].pulls;
            if up {
                pulls.up |= 1 << b;
            } else if down {
                pulls.down |= 1 << b;
            } else if error {
                pulls.error |= 1 << b;
            }
            for &(n2, b2) in m {
                if (n2, b2) != (n, b) {
                    *segs[n as usize].entry((n2, b2 as i32 - b as i32)).or_default() |= 1 << b;
                }
            }
        }
    }
    for (n, s) in nets.iter_mut().zip(segs) {
        n.segments = s.into_iter().map(|((net, shift), mask)| Segment { net, shift, mask }).collect();
    }
    let port_net = port_id
        .iter()
        .map(|p| {
            // A component's own second port at the same place does not count.
            p.iter()
                .map(|&i| {
                    let own = p.iter().filter(|&&j| j == i).count() as u32;
                    (net_of[i as usize], wired[i as usize] || ends_at[i as usize] > own)
                })
                .collect()
        })
        .collect();
    Circuit { comps, nets, port_net, port_pin }
}

/// A component instance in the flat netlist.
#[derive(Clone, Debug)]
pub struct Cell {
    pub kind: CellKind,
    /// First entry in `Netlist::port_net` and `port_slot`.
    pub ports: u32,
    /// Nesting depth of the circuit it is in.
    pub depth: u32,
}

#[derive(Clone, Debug)]
pub enum CellKind {
    Std(Kind),
    /// Input pin of a subcircuit. Ports: outside (read), inside (driven).
    LinkIn {
        pull: Pull,
        tristate: bool,
        width: u32,
        has_outputs: bool,
    },
    /// Output pin of a subcircuit. Ports: inside (read), outside (driven).
    LinkOut,
}

#[derive(Clone, Debug)]
pub struct Net {
    /// 0 when the connected ports disagree about the width.
    pub width: u32,
    pub pulls: u32,
    pub drivers: (u32, u32),
    pub segments: (u32, u32),
    pub dependents: (u32, u32),
    pub sinks: (u32, u32),
}

/// A cell to evaluate when a net changes. For a bidirectional port, only when
/// the net differs from what the port itself drives.
#[derive(Clone, Copy, Debug)]
pub struct Sink {
    pub cell: u32,
    pub unless_drives: u32,
}

pub struct TopPin {
    pub label: String,
    pub loc: Loc,
    pub output: bool,
    pub width: u32,
    pub net: u32,
    pub cell: u32,
}

pub struct Memory {
    pub cell: u32,
    pub label: String,
}

pub struct Netlist {
    pub nets: Vec<Net>,
    pub pulls: Vec<Pulls>,
    pub segments: Vec<Segment>,
    pub dependents: Vec<u32>,
    pub sinks: Vec<Sink>,
    pub cells: Vec<Cell>,
    pub port_net: Vec<u32>,
    /// Driver slot per port, `NONE` for ports whose value nobody sees.
    pub port_slot: Vec<u32>,
    pub slot_net: Vec<u32>,
    /// Nets and cells ordered by depth: `[start, end)` per level.
    pub net_levels: Vec<(u32, u32)>,
    pub cell_levels: Vec<Vec<u32>>,
    pub clocks: Vec<u32>,
    pub pins: Vec<TopPin>,
    pub memories: Vec<Memory>,
    pub max_delay: u32,
    pub sim_limit: u32,
    pub sim_rand: u32,
}

pub fn gate_delay(kind: &Kind) -> u32 {
    use Kind::*;
    match *kind {
        Mux { .. } | Demux { .. } | PriorityEncoder { .. } | BitSelector { .. } => 3,
        Adder { width } | Negator { width } | Absolute { width } => width + 2,
        Comparator { width, .. } | MinMax { width, .. } => width + 2,
        Subtractor { width } => width + 4,
        Multiplier { width, .. } | Divider { width, .. } => width * (width + 2),
        Shifter { width, .. } => width * 3,
        BitAdder { out, .. } | BitFinder { out, .. } => out,
        FlipFlop { .. } => 5,
        Register { .. } | Counter { .. } => 8,
        ShiftRegister { .. } | Random { .. } => 4,
        Ram(_) | Rom(_) => 10,
        Ttl { .. } => crate::ttl::MAX_DELAY,
        _ => 1,
    }
}

struct Builder<'a> {
    prj: &'a Project,
    circuits: HashMap<usize, Circuit>,
    loading: Vec<usize>,
    /// Raw cells: kind, depth, per-port (net, direction).
    cells: Vec<(CellKind, u32, Vec<(u32, Dir)>)>,
    nets: Vec<(LocalNet, u32)>,
    pins: Vec<TopPin>,
    memories: Vec<Memory>,
}

impl Builder<'_> {
    /// Analyses circuit `i` and, first, everything it contains.
    fn load(&mut self, i: usize) -> Result<(), String> {
        if self.circuits.contains_key(&i) {
            return Ok(());
        }
        let raw = &self.prj.circuits[i];
        if self.loading.contains(&i) {
            return Err(format!("circuit '{}' contains itself", raw.name));
        }
        self.loading.push(i);
        let mut comps = vec![];
        let mut port_pin = HashMap::new();
        let mut problems = std::collections::BTreeSet::new();
        for rc in &raw.comps {
            let mut c = match build(rc, self.prj) {
                Ok(c) => c,
                Err(e) => {
                    problems.insert(e);
                    continue;
                }
            };
            if let Kind::Subcircuit(k) = c.kind {
                self.load(k)?;
                let child = &self.circuits[&k];
                let ports = subcircuit_ports(&self.prj.circuits[k], &child.comps, c.facing);
                c.ports = ports
                    .iter()
                    .map(|&(at, p)| {
                        let Kind::Pin { output, width, .. } = child.comps[p].kind else { unreachable!() };
                        Port { at, dir: if output { Dir::Out } else { Dir::In }, width }
                    })
                    .collect();
            }
            comps.push(c);
        }
        if !problems.is_empty() {
            let list: Vec<String> = problems.into_iter().collect();
            return Err(format!("circuit '{}': {}", raw.name, list.join("; ")));
        }
        self.loading.pop();
        separate_stacked(&mut comps);
        clean_labels(&raw.name, &mut comps);
        for (n, c) in comps.iter().enumerate() {
            if let Kind::Subcircuit(k) = c.kind {
                let ports = subcircuit_ports(&self.prj.circuits[k], &self.circuits[&k].comps, c.facing);
                port_pin.insert(n, ports.into_iter().map(|p| p.1).collect());
            }
        }
        self.circuits.insert(i, analyse(comps, &raw.wires, port_pin));
        Ok(())
    }

    /// Adds an instance of circuit `i`. `outer` maps its pins to outside nets.
    fn instantiate(&mut self, i: usize, depth: u32, outer: Option<&HashMap<usize, u32>>) {
        let circuit = self.circuits.remove(&i).unwrap();
        let base = self.nets.len() as u32;
        for n in &circuit.nets {
            let segments = n.segments.iter().map(|s| Segment { net: s.net + base, ..*s }).collect();
            self.nets.push((LocalNet { width: n.width, pulls: n.pulls, segments }, depth));
        }
        let has_outputs =
            outer.is_some_and(|o| o.keys().any(|&p| matches!(circuit.comps[p].kind, Kind::Pin { output: true, .. })));
        for (ci, c) in circuit.comps.iter().enumerate() {
            let conn = &circuit.port_net[ci];
            let mut ports: Vec<(u32, Dir)> = conn.iter().zip(&c.ports).map(|(&(n, _), p)| (n + base, p.dir)).collect();
            let kind = match &c.kind {
                Kind::Inert | Kind::Splitter(_) | Kind::Tunnel(_) | Kind::PullResistor(_) => continue,
                Kind::Subcircuit(k) => {
                    let map = circuit.port_pin[&ci].iter().zip(&ports).map(|(&pin, p)| (pin, p.0)).collect();
                    self.instantiate(*k, depth + 1, Some(&map));
                    continue;
                }
                Kind::Pin { output, pull, tristate, width } => {
                    let inside = ports[0].0;
                    if let Some(&outside) = outer.and_then(|o| o.get(&ci)) {
                        if *output {
                            ports = vec![(inside, Dir::In), (outside, Dir::Out)];
                            CellKind::LinkOut
                        } else {
                            ports = vec![(outside, Dir::In), (inside, Dir::InOut)];
                            CellKind::LinkIn { pull: *pull, tristate: *tristate, width: *width, has_outputs }
                        }
                    } else {
                        if outer.is_none() {
                            self.pins.push(TopPin {
                                label: c.label.clone(),
                                loc: c.loc,
                                output: *output,
                                width: *width,
                                net: inside,
                                cell: self.cells.len() as u32,
                            });
                        }
                        ports[0].1 = if *output { Dir::In } else { Dir::InOut };
                        CellKind::Std(c.kind.clone())
                    }
                }
                Kind::Gate { op, invert, negated, out, width } => {
                    // Unconnected inputs are ignored, or make the output an error.
                    let used: Vec<usize> = (0..conn.len() - 1).filter(|&k| conn[k + 1].1).collect();
                    if used.is_empty() || (self.prj.gate_undefined_error && used.len() < conn.len() - 1) {
                        ports.truncate(1);
                        CellKind::Std(Kind::Drive(Value::error(*width)))
                    } else {
                        let negated = used.iter().enumerate().fold(0, |m, (to, &from)| m | (negated >> from & 1) << to);
                        ports = std::iter::once(ports[0]).chain(used.iter().map(|&k| ports[k + 1])).collect();
                        CellKind::Std(Kind::Gate { op: *op, invert: *invert, negated, out: *out, width: *width })
                    }
                }
                k => {
                    if matches!(k, Kind::Ram(_) | Kind::Rom(_)) {
                        self.memories.push(Memory { cell: self.cells.len() as u32, label: c.label.clone() });
                    }
                    // An unconnected enable input that carries an error (from
                    // nowhere) cannot happen, so connectedness ends here.
                    CellKind::Std(k.clone())
                }
            };
            self.cells.push((kind, depth, ports));
        }
        self.circuits.insert(i, circuit);
    }
}

fn group<T: Copy>(n: usize, items: &[(u32, T)]) -> (Vec<(u32, u32)>, Vec<T>) {
    let mut count = vec![0u32; n + 1];
    for (k, _) in items {
        count[*k as usize + 1] += 1;
    }
    for i in 0..n {
        count[i + 1] += count[i];
    }
    let ranges = (0..n).map(|i| (count[i], count[i + 1])).collect();
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| items[i].0);
    (ranges, order.into_iter().map(|i| items[i].1).collect())
}

/// Flattens the hierarchy below circuit `top`.
pub fn compile(prj: &Project, top: usize) -> Result<Netlist, String> {
    let mut b = Builder {
        prj,
        circuits: HashMap::new(),
        loading: vec![],
        cells: vec![],
        nets: vec![],
        pins: vec![],
        memories: vec![],
    };
    b.load(top)?;
    b.instantiate(top, 0, None);
    let Builder { cells: raw_cells, nets: raw_nets, mut pins, memories, .. } = b;

    // Renumber nets by depth so that a level can be initialised as a block.
    let mut order: Vec<u32> = (0..raw_nets.len() as u32).collect();
    order.sort_by_key(|&n| raw_nets[n as usize].1);
    let mut new_id = vec![0u32; order.len()];
    for (new, &old) in order.iter().enumerate() {
        new_id[old as usize] = new as u32;
    }
    let depth_count = raw_nets.iter().map(|n| n.1).chain(raw_cells.iter().map(|c| c.1)).max().unwrap_or(0) + 1;
    let mut net_levels = vec![(0, 0); depth_count as usize];
    let mut at = 0;
    for (d, level) in net_levels.iter_mut().enumerate() {
        let n = order[at as usize..].iter().take_while(|&&n| raw_nets[n as usize].1 == d as u32).count() as u32;
        *level = (at, at + n);
        at += n;
    }

    let mut cell_levels = vec![vec![]; depth_count as usize];
    let mut cells = vec![];
    let mut port_net = vec![];
    let mut port_dir = vec![];
    let mut clocks = vec![];
    let mut max_delay = 1;
    for (i, (kind, depth, ports)) in raw_cells.into_iter().enumerate() {
        if let CellKind::Std(k) = &kind {
            max_delay = max_delay.max(gate_delay(k));
            if matches!(k, Kind::Clock(_)) {
                clocks.push(i as u32);
            }
        }
        cell_levels[depth as usize].push(i as u32);
        cells.push(Cell { kind, ports: port_net.len() as u32, depth });
        for (n, d) in ports {
            port_net.push(new_id[n as usize]);
            port_dir.push((i as u32, d));
        }
    }
    let width_of = |n: u32| raw_nets[order[n as usize] as usize].0.width.unwrap_or(0);

    // Which nets does anybody look at?
    let mut seen = vec![false; order.len()];
    for p in &mut pins {
        p.net = new_id[p.net as usize];
        seen[p.net as usize] = true;
    }
    for (p, &(_, d)) in port_dir.iter().enumerate() {
        seen[port_net[p] as usize] |= d != Dir::Out;
    }
    let mut dep_items = vec![];
    for n in 0..order.len() as u32 {
        for s in &raw_nets[order[n as usize] as usize].0.segments {
            let from = new_id[s.net as usize];
            if from != n {
                dep_items.push((from, n));
            }
        }
    }
    dep_items.sort_unstable();
    dep_items.dedup();
    dep_items.retain(|&(_, to)| seen[to as usize]);
    for &(from, _) in &dep_items {
        seen[from as usize] = true;
    }

    let mut port_slot = vec![NONE; port_net.len()];
    let mut by_net: Vec<usize> = (0..port_net.len())
        .filter(|&p| port_dir[p].1 != Dir::In && seen[port_net[p] as usize] && width_of(port_net[p]) > 0)
        .collect();
    by_net.sort_by_key(|&p| port_net[p]);
    let mut driver_range = vec![(0, 0); order.len()];
    let mut slot_net = vec![];
    for p in by_net {
        let n = port_net[p] as usize;
        let s = slot_net.len() as u32;
        if driver_range[n].1 == 0 {
            driver_range[n].0 = s;
        }
        driver_range[n].1 = s + 1;
        port_slot[p] = s;
        slot_net.push(n as u32);
    }

    let mut sink_items = vec![];
    for (p, &(cell, d)) in port_dir.iter().enumerate() {
        let is_pin = !matches!(cells[cell as usize].kind, CellKind::Std(Kind::Ram(_) | Kind::Ttl { .. }));
        match d {
            Dir::Out => {}
            // Pins watch their own net unconditionally.
            Dir::InOut if !is_pin => sink_items.push((port_net[p], Sink { cell, unless_drives: port_slot[p] })),
            _ => sink_items.push((port_net[p], Sink { cell, unless_drives: NONE })),
        }
    }
    let (sink_ranges, sinks) = group(order.len(), &sink_items);
    let (dep_ranges, dependents) = group(order.len(), &dep_items);

    let mut pulls = vec![];
    let mut segments = vec![];
    let nets = (0..order.len())
        .map(|n| {
            let local = &raw_nets[order[n] as usize].0;
            let first = segments.len() as u32;
            segments.extend(local.segments.iter().map(|s| Segment { net: new_id[s.net as usize], ..*s }));
            let pull = if local.pulls.any() {
                pulls.push(local.pulls);
                pulls.len() as u32 - 1
            } else {
                NONE
            };
            Net {
                width: local.width.unwrap_or(0),
                pulls: pull,
                drivers: driver_range[n],
                segments: (first, segments.len() as u32),
                dependents: dep_ranges[n],
                sinks: sink_ranges[n],
            }
        })
        .collect();

    Ok(Netlist {
        nets,
        pulls,
        segments,
        dependents,
        sinks,
        cells,
        port_net,
        port_slot,
        slot_net,
        net_levels,
        cell_levels,
        clocks,
        pins,
        memories,
        max_delay,
        sim_limit: prj.sim_limit,
        sim_rand: prj.sim_rand,
    })
}

/// Every component of every circuit with its port positions, for comparing the
/// geometry with the original program.
pub fn dump_ports(prj: &Project) -> Result<String, String> {
    let mut b = Builder {
        prj,
        circuits: HashMap::new(),
        loading: vec![],
        cells: vec![],
        nets: vec![],
        pins: vec![],
        memories: vec![],
    };
    let mut out = String::new();
    for i in 0..prj.circuits.len() {
        b.load(i)?;
        let mut lines: Vec<String> = b.circuits[&i]
            .comps
            .iter()
            .filter(|c| c.name != "Text")
            .map(|c| {
                let ports: Vec<String> = (0..c.ports.len())
                    .map(|k| {
                        let d = match c.ports[k].dir {
                            Dir::In => "i",
                            Dir::Out => "o",
                            Dir::InOut => "b",
                        };
                        format!(" {}{}{}", c.port_loc(k), d, c.ports[k].width)
                    })
                    .collect();
                format!("{} {} {}:{}\n", prj.circuits[i].name, c.name, c.loc, ports.concat())
            })
            .collect();
        lines.sort();
        out.extend(lines);
    }
    Ok(out)
}
