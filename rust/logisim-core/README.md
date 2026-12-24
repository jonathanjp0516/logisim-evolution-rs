# logisim-core

A simulation core for Logisim-evolution projects, written in Rust. It is a
command-line program that reads a `.circ` file and simulates it without a user
interface, as `java -jar logisim-evolution.jar --tty ...` does. The Java program
in this repository is not changed by it and does not use it.

```bash
cargo build --release
```

```bash
target/release/logisim-core --tty table circuit.circ
```

`logisim-core --help` lists the options. Without an output pin named `halt`,
`table` prints the truth table; with one, the circuit's clocks run until that
pin is 1. `--tty tty` and `--tty stats` are not available yet.

## Supported components

- Wiring: wires, Splitter, Pin, Probe, Tunnel, Pull Resistor, Clock, Constant,
  Power, Ground, POR, Do Not Connect, Bit Extender, Transistor,
  Transmission Gate
- Gates: all but PLA
- Plexers: all
- Arithmetic: Adder, Subtractor, Multiplier, Divider, Negator, Absolute, MinMax,
  Comparator, Shifter, Bit Adder, Bit Finder
- Memory: D/T/J-K/S-R Flip-Flop, Register, Counter, Shift Register, Random,
  RAM, ROM
- TTL: all but the 74123, whose pulses last for some real time and so differ from
  run to run
- LED, Text and subcircuits, including custom appearances

Everything else is refused with an error that names the component: exponentiation,
square root and floating point, Dual RAM, the 74123, SoC, BFH, TCL, HDL components, most
of the I/O library, and external libraries.

## How it is checked

`cargo test --release` runs the circuits in `tests/golden` and compares output
and exit status with what the Java version printed for them.

`tools/compare/compare.sh` generates random circuits, runs both programs, and
reports every difference. Results for this version:

| Circuits | Compared | Different | Java exception |
| --- | ---: | ---: | ---: |
| Combinational, truth table | 1080 | 0 | 0 |
| Clocked, value after every half cycle | 2500 | 0 | 0 |
| Tangled wires and splitters | 1000 | 0 | 2 |
| TTL chips, value after every half cycle or truth table | 6800 | 0 | 21 |

75 of the clocked circuits oscillate, and stop at the same step in both
programs. Port positions were compared for 22,028 components; 6 differ, all of
them subcircuit boxes with two pins at the same place (see below).

The TTL circuits take every chip in turn, some with supply pins, floating or
conflicting inputs. Together they show each output of each chip at 0 and at 1.
Port positions are the same for all 84 chips in every direction, with and
without supply pins.

Known differences:

- Java orders pins that lie at exactly the same place by hash code; here they
  keep the order of the file.
- When a 7474, 74175, 74273, 74377 or 74670 stores an input that is not
  connected, Java throws an exception (`unrecognized value -`). This program
  stores an unknown value and goes on.
- On some short circuits between nets of different widths Java throws an
  exception (`mismatched widths in Value.combineLikeWidths`). This program
  carries on.
- Labels that are not valid HDL names get a random suffix in Java and a fixed
  one here.
- A ROM without a `contents` attribute, which Java never writes, takes 8-bit
  images in Java.

Real projects have hardly been tested: the comparison is based on generated
circuits.

## Speed

Measured with OpenJDK 21 on a 2.1 GHz Xeon virtual machine, one program at a
time. The circuits come from `tools/compare/genbench.py`. Clocked circuits show
the rate that `--tty speed` prints, which leaves out start-up; tables show the
time of the whole run. The Rust numbers are the median of three runs, the Java
numbers are single runs.

| Circuit | Java | Rust | Ratio |
| --- | ---: | ---: | ---: |
| `acc`: 8 accumulators made of gates, 32 bit | 331 Hz | 7,165 Hz | 22 |
| `cpu`: small 32-bit processor | 65,327 Hz | 710,949 Hz | 11 |
| `cpu16`: 16 of these processors | 3,602 Hz | 55,176 Hz | 15 |
| `mul6`: truth table of a 6 x 6 multiplier | 15.1 s | 0.28 s | 54 |
| `mul7`: truth table of a 7 x 7 multiplier | over 100 s | 1.6 s | over 60 |

Memory use was 13 MB, against 220 to 960 MB for Java with its default heap
settings.

## Licence

GPL-3.0-or-later, like Logisim-evolution, from which the behaviour of all
components is derived.
