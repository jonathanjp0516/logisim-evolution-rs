//! Text output compatible with the original's `--tty` mode.

use crate::netlist::{Netlist, TopPin};
use crate::sim::Sim;
use crate::value::Value;
use std::collections::HashSet;
use std::io::{self, BufWriter, Write};
use std::time::Instant;

#[derive(Default)]
pub struct Options {
    table: bool,
    speed: bool,
    halt: bool,
    binary: bool,
    hex: bool,
    csv: bool,
    tabs: bool,
    /// (label or "", path)
    pub images: Vec<(String, String)>,
    pub max_ticks: Option<u64>,
}

impl Options {
    pub fn parse_formats(&mut self, list: &str) -> Result<(), String> {
        for f in list.split(',') {
            *match f.trim() {
                "table" => &mut self.table,
                "speed" => &mut self.speed,
                "halt" => &mut self.halt,
                "binary" => &mut self.binary,
                "hex" => &mut self.hex,
                "csv" => &mut self.csv,
                "tabs" => &mut self.tabs,
                f @ ("tty" | "stats") => return Err(format!("--tty {f} is not supported by the Rust core yet")),
                f => return Err(format!("unknown --tty format '{f}'")),
            } = true;
        }
        Ok(())
    }
    pub fn any_output(&self) -> bool {
        self.table || self.speed || self.halt || self.binary || self.hex || self.csv || self.tabs
    }

    fn format(&self, v: Value) -> String {
        if self.binary {
            v.to_grouped_string()
        } else if self.hex {
            v.to_hex_string()
        } else if v.width <= 6 {
            v.to_binary_string()
        } else {
            format!("0x{}", v.to_hex_string())
        }
    }
}

/// Reduces a label to an identifier; characters that cannot start one but
/// come first are moved to the end.
fn valid_label(label: &str) -> Option<String> {
    let (mut out, mut tail) = (String::new(), String::new());
    let mut after_blank = false;
    for c in label.chars() {
        if c.is_alphabetic() || c == '_' || c == '$' {
            if std::mem::take(&mut after_blank) {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
        } else if c.is_alphanumeric() {
            if out.is_empty() { &mut tail } else { &mut out }.push(c);
            after_blank = false;
        } else if c.is_whitespace() {
            after_blank = true;
        }
    }
    (!out.is_empty()).then(|| out + &tail)
}

/// Pin indices from top to bottom with unique names.
fn name_pins(pins: &[TopPin]) -> Vec<(usize, String)> {
    let mut order: Vec<usize> = (0..pins.len()).collect();
    order.sort_by_key(|&i| (pins[i].loc.y, pins[i].loc.x));
    let mut taken: HashSet<String> = HashSet::new();
    let mut names: Vec<Option<String>> = vec![None; pins.len()];
    for &i in &order {
        if let Some(mut l) = valid_label(&pins[i].label) {
            if taken.contains(&l) {
                let n = (2..).find(|n| !taken.contains(&format!("{l}{n}"))).unwrap();
                l = format!("{l}{n}");
            }
            taken.insert(l.clone());
            names[i] = Some(l);
        }
    }
    for &i in &order {
        if names[i].is_none() {
            let choice = if pins[i].output { "xyzuvwst" } else { "abcdefgh" };
            let l = choice
                .chars()
                .map(String::from)
                .chain((2..).map(|n| format!("x{n}")))
                .find(|l| !taken.contains(l))
                .unwrap();
            taken.insert(l.clone());
            names[i] = Some(l);
        }
    }
    order.into_iter().map(|i| (i, names[i].take().unwrap())).collect()
}

fn truth_table(nl: &Netlist, pins: &[(usize, String)], opts: &Options, out: &mut impl Write) -> Result<(), String> {
    let (inputs, outputs): (Vec<_>, Vec<_>) = pins.iter().partition(|p| !nl.pins[p.0].output);
    let bits: u32 = inputs.iter().map(|p| nl.pins[p.0].width).sum();
    if bits > 30 {
        return Err(format!("{bits} input bits are too many for a truth table"));
    }
    let headers: Vec<String> = inputs
        .iter()
        .chain(&outputs)
        .map(|(i, name)| match nl.pins[*i].width {
            1 => name.clone(),
            w => format!("{name}[{w}]"),
        })
        .collect();
    let mut widths: Vec<usize> = vec![];
    let sep = if opts.tabs {
        "\t"
    } else if opts.csv {
        ","
    } else {
        " "
    };
    let mut sim = Sim::new(nl);
    let mut line = |cells: &[String], widths: &[usize]| {
        let cells: Vec<String> = cells.iter().zip(widths).map(|(c, w)| format!("{c:>w$}")).collect();
        writeln!(out, "{}", cells.join(sep)).map_err(|e| e.to_string())
    };
    for row in 0..1u64 << bits {
        if row > 0 {
            sim.reset();
        }
        let mut cells = vec![];
        let mut left = bits;
        for (i, _) in &inputs {
            let w = nl.pins[*i].width;
            left -= w;
            let v = Value::known(w, row >> left);
            sim.drive_pin(*i, v);
            cells.push(opts.format(v));
        }
        sim.propagate();
        for (i, _) in &outputs {
            let v = if sim.is_oscillating() { Value::error(nl.pins[*i].width) } else { sim.read_pin(*i) };
            cells.push(opts.format(v));
        }
        if row == 0 {
            widths = if opts.tabs || opts.csv {
                vec![0; headers.len()]
            } else {
                headers.iter().zip(&cells).map(|(h, c)| h.len().max(c.len())).collect()
            };
            line(&headers, &widths)?;
        }
        line(&cells, &widths)?;
    }
    Ok(())
}

fn load_images(nl: &Netlist, sim: &mut Sim, opts: &Options) -> Result<(), String> {
    let mut used = HashSet::new();
    for (i, m) in nl.memories.iter().enumerate() {
        let find = |l: &str| opts.images.iter().rposition(|(label, _)| label == l);
        if let Some(k) = find(&m.label).or_else(|| find("")) {
            let path = &opts.images[k].1;
            let text = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            let (a, d) = sim.memory_size(i);
            let words = crate::hex::image(&String::from_utf8_lossy(&text), a, d).map_err(|e| format!("{path}: {e}"))?;
            sim.load_memory(i, words);
            used.insert(&opts.images[k].0);
        }
    }
    match opts.images.iter().find(|i| !used.contains(&i.0)) {
        Some((label, path)) if label.is_empty() => Err(format!("found no memory for {path}")),
        Some((label, path)) => Err(format!("found no memory labelled '{label}' for {path}")),
        None => Ok(()),
    }
}

fn print_speed(ticks: u64, seconds: f64) {
    let hertz = ticks as f64 / seconds;
    let digits = if hertz >= 100.0 {
        0
    } else if hertz >= 10.0 {
        1
    } else {
        2
    };
    println!("{hertz:.digits$} Hz ({ticks} ticks in {:.0} milliseconds)", seconds * 1000.0);
}

/// Returns the exit status: 0 halted by pin, 1 oscillation, 2 tick limit.
pub fn run(nl: &Netlist, opts: &Options) -> Result<u8, String> {
    let pins = name_pins(&nl.pins);
    let halt = pins.iter().find(|(i, n)| nl.pins[*i].output && n == "halt").map(|p| p.0);
    let mut out = BufWriter::new(io::stdout().lock());
    if halt.is_none() && opts.table {
        truth_table(nl, &pins, opts, &mut out)?;
        out.flush().map_err(|e| e.to_string())?;
        return Ok(0);
    }
    if nl.clocks.is_empty() && opts.max_ticks.is_none() && halt.is_none() {
        return Err("the circuit has neither a clock nor an output pin 'halt', so it would run forever".into());
    }

    let mut sim = Sim::new(nl);
    sim.propagate();
    if !opts.images.is_empty() {
        load_images(nl, &mut sim, opts)?;
        sim.propagate();
    }
    let shown: Vec<usize> = pins.iter().map(|p| p.0).filter(|&i| nl.pins[i].output && Some(i) != halt).collect();
    let mut previous: Option<Vec<Value>> = None;
    let mut ticks = 0;
    let start = Instant::now();
    let code = loop {
        if opts.table {
            let now: Vec<Value> = shown.iter().map(|&i| sim.read_pin(i)).collect();
            if previous.as_ref() != Some(&now) {
                let cells: Vec<String> = now.iter().map(Value::to_grouped_string).collect();
                writeln!(out, "{}", cells.join("\t")).map_err(|e| e.to_string())?;
                previous = Some(now);
            }
        }
        if halt.is_some_and(|h| sim.read_pin(h) == Value::TRUE) {
            break 0;
        }
        if sim.is_oscillating() {
            break 1;
        }
        if opts.max_ticks == Some(ticks) {
            break 2;
        }
        ticks += 1;
        sim.toggle_clocks();
        sim.propagate();
    };
    let elapsed = start.elapsed().as_secs_f64();
    out.flush().map_err(|e| e.to_string())?;
    drop(out);
    match code {
        0 if opts.halt => eprintln!("halted due to halt pin"),
        1 => eprintln!("halted due to detected oscillation"),
        2 => eprintln!("stopped after {ticks} ticks"),
        _ => {}
    }
    if opts.speed {
        print_speed(ticks, elapsed);
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels() {
        assert_eq!(valid_label("my out"), Some("myOut".into()));
        assert_eq!(valid_label("1abc!"), Some("abc1".into()));
        assert_eq!(valid_label("12"), None);
        assert_eq!(valid_label(""), None);
    }
}
