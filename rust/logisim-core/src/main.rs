//! `logisim-core`: runs Logisim-evolution projects without a user interface.

mod circ;
mod component;
mod geom;
mod hex;
mod netlist;
mod sim;
mod ttl;
mod tty;
mod value;

use std::process::ExitCode;

const USAGE: &str = "\
Usage: logisim-core --tty FORMATS [OPTIONS] FILE.circ

FORMATS is a comma-separated list:
  table    print the truth table, or the outputs of each half clock cycle if
           the circuit has an output pin named 'halt'
  binary, hex    number format of the truth table
  csv, tabs      column separator of the truth table
  halt     tell why the simulation ended
  speed    print the simulation speed when it ends

Options:
  -l, --load IMAGE [LABEL]    load a memory image into the RAM/ROM with this
                              label, or into all others without one
      --toplevel-circuit NAME simulate this circuit instead of the main one
      --max-ticks N           stop after N half clock cycles (exit status 2)
      --dump-ports            list all components with their port positions
";

fn run() -> Result<u8, String> {
    let mut args = std::env::args().skip(1).peekable();
    let mut opts = tty::Options::default();
    let (mut file, mut top, mut dump) = (None, None, false);
    let need = |v: Option<String>, what: &str| v.ok_or_else(|| format!("{what} needs a value"));
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(0);
            }
            "-t" | "--tty" => opts.parse_formats(&need(args.next(), &a)?)?,
            "-l" | "--load" => {
                let path = need(args.next(), &a)?;
                let label = args.next_if(|n| !n.starts_with('-') && !n.ends_with(".circ"));
                opts.images.push((label.unwrap_or_default(), path));
            }
            "--toplevel-circuit" => top = Some(need(args.next(), &a)?),
            "--max-ticks" => {
                opts.max_ticks =
                    Some(need(args.next(), &a)?.parse().map_err(|_| "--max-ticks needs a number".to_string())?)
            }
            "--dump-ports" => dump = true,
            _ if a.starts_with('-') => return Err(format!("unknown option {a}\n\n{USAGE}")),
            _ if file.is_some() => return Err("more than one project file given".into()),
            _ => file = Some(a),
        }
    }
    let file = file.ok_or(USAGE)?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
    let prj = circ::parse(&text).map_err(|e| format!("{file}: {e}"))?;
    if dump {
        print!("{}", netlist::dump_ports(&prj)?);
        return Ok(0);
    }
    if !opts.any_output() {
        return Err(format!("nothing to do; give --tty and at least one format\n\n{USAGE}"));
    }
    let top = match top {
        None => prj.main,
        Some(n) => prj
            .circuits
            .iter()
            .position(|c| c.name == circ::valid_label(&n))
            .ok_or(format!("no circuit named '{n}'"))?,
    };
    let nl = netlist::compile(&prj, top)?;
    tty::run(&nl, &opts)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("logisim-core: {e}");
            ExitCode::from(255)
        }
    }
}
