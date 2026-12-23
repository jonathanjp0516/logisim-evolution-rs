//! Reader for the XML `.circ` project format.
//!
//! This only turns the file into plain data; what a component means is decided
//! in [`crate::component`].

use crate::geom::{Facing, Loc};
use std::collections::HashMap;

/// Logisim version that wrote the file. Some attribute defaults depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32, /** release (true) or suffixed build */ pub bool);

impl Version {
    pub const fn release(a: u32, b: u32, c: u32) -> Version {
        Version(a, b, c, true)
    }
    fn parse(s: &str) -> Version {
        let end = {
            let mut dots = 0;
            s.char_indices()
                .find(|&(_, c)| {
                    if c == '.' {
                        dots += 1;
                    }
                    !(c.is_ascii_digit() || c == '.') || dots > 2
                })
                .map_or(s.len(), |(i, _)| i)
        };
        let nums: Vec<u32> = s[..end].split('.').filter_map(|p| p.parse().ok()).collect();
        match nums[..] {
            [a, b, c] => Version(a, b, c, s[end..].is_empty()),
            _ => Version(0, 0, 0, true),
        }
    }
}

pub type Attrs = HashMap<String, String>;

#[derive(Debug)]
pub struct RawComp {
    pub name: String,
    /// `None` for an instance of a circuit of this project.
    pub lib: Option<String>,
    pub loc: Loc,
    pub attrs: Attrs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Classic,
    Fpga,
    Evolution,
    Custom,
}

#[derive(Debug, Default)]
pub struct CustomShape {
    /// (position of the port in the drawing, location of its pin)
    pub ports: Vec<(Loc, Loc)>,
    pub anchor: Option<(Loc, Facing)>,
}

#[derive(Debug)]
pub struct RawCircuit {
    pub name: String,
    pub comps: Vec<RawComp>,
    pub wires: Vec<(Loc, Loc)>,
    pub appearance: Appearance,
    pub fixed_size: bool,
    pub custom: CustomShape,
}

#[derive(Debug)]
pub struct Project {
    pub version: Version,
    pub holy_cross: bool,
    pub circuits: Vec<RawCircuit>,
    pub main: usize,
    pub sim_limit: u32,
    pub sim_rand: u32,
    pub gate_undefined_error: bool,
}

type Node<'a> = roxmltree::Node<'a, 'a>;

fn elements<'a>(n: Node<'a>, tag: &'static str) -> impl Iterator<Item = Node<'a>> {
    n.children().filter(move |c| c.has_tag_name(tag))
}

fn attr_list(n: Node) -> Attrs {
    elements(n, "a")
        .filter_map(|a| {
            let v = match a.attribute("val") {
                Some(v) => v.to_string(),
                None => a.descendants().filter(|t| t.is_text()).filter_map(|t| t.text()).collect(),
            };
            Some((a.attribute("name")?.to_string(), v))
        })
        .collect()
}

fn num(s: Option<&str>) -> Option<f64> {
    s?.trim().parse().ok()
}

fn read_custom(appear: Node) -> Result<CustomShape, String> {
    let mut shape = CustomShape::default();
    for e in appear.children().filter(|e| e.is_element()) {
        let tag = e.tag_name().name();
        if !matches!(tag, "circ-port" | "circ-anchor" | "circ-origin") {
            continue;
        }
        let bad = || format!("malformed <{tag}> in circuit appearance");
        let x = num(e.attribute("x")).ok_or_else(bad)?;
        let y = num(e.attribute("y")).ok_or_else(bad)?;
        let (w, h) = num(e.attribute("width")).zip(num(e.attribute("height"))).unwrap_or((0.0, 0.0));
        let round = |v: f64| (v + 0.5).floor() as i32;
        let at = Loc::snapped(round(x + w / 2.0), round(y + h / 2.0));
        if tag == "circ-port" {
            let pin = e.attribute("pin").and_then(Loc::parse_pair).ok_or_else(bad)?;
            shape.ports.push((at, pin));
        } else {
            let f = e.attribute("facing").and_then(Facing::parse).unwrap_or(Facing::East);
            shape.anchor = Some((at, f));
        }
    }
    Ok(shape)
}

/// Labels and circuit names that are no valid HDL identifiers are rewritten
/// when a project is loaded. This changes the size of circuit boxes, so it has
/// to be done here as well. The original appends a random suffix; this one
/// depends on the label only.
pub fn valid_label(label: &str) -> String {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let ok = label.starts_with(|c: char| c.is_ascii_alphabetic())
        && label.chars().all(word)
        && !label.ends_with('_')
        && !label.contains("__");
    if ok {
        return label.to_string();
    }
    let trimmed = label.trim_matches(|c| c <= ' ');
    let mut s = if trimmed.is_empty() { "L_".to_string() } else { trimmed.replace(['!', '~'], "NOT_") };
    if !s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        s.insert_str(0, "L_");
    }
    let mut out = String::new();
    for c in s.encode_utf16().map(|u| char::from_u32(u as u32).filter(|&c| word(c)).unwrap_or('_')) {
        if c != '_' || !out.ends_with('_') {
            out.push(c);
        }
    }
    if out.ends_with('_') {
        out.pop();
    }
    if out != trimmed {
        let hash = label.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193));
        out += &format!("_{hash:08x}");
    }
    out
}

fn read_circuit(n: Node, libs: &HashMap<String, String>, hc: bool) -> Result<RawCircuit, String> {
    let name = valid_label(n.attribute("name").ok_or("a circuit has no name")?);
    let ctx = |m: String| format!("circuit '{name}': {m}");
    let attrs = attr_list(n);
    let custom = match elements(n, "appear").next() {
        Some(a) => read_custom(a).map_err(ctx)?,
        None => CustomShape::default(),
    };
    let has_custom = elements(n, "appear").any(|a| a.children().any(|c| c.is_element()));
    let appearance = if attrs.contains_key("circuitnamedbox") {
        if has_custom {
            Appearance::Custom
        } else {
            Appearance::Evolution
        }
    } else {
        match attrs.get("appearance").map(String::as_str) {
            None if has_custom => Appearance::Custom,
            None if hc => Appearance::Fpga,
            None | Some("classic") => Appearance::Classic,
            Some("evolution") => Appearance::Fpga,
            Some("custom") => Appearance::Custom,
            _ => Appearance::Evolution,
        }
    };
    let mut comps = vec![];
    for c in elements(n, "comp") {
        let cname = c.attribute("name").ok_or_else(|| ctx("component without a name".into()))?;
        let loc = c
            .attribute("loc")
            .and_then(Loc::parse_pair)
            .ok_or_else(|| ctx(format!("component '{cname}' has no valid location")))?;
        let lib = match c.attribute("lib").filter(|l| !l.is_empty()) {
            None => None,
            Some(id) => Some(
                libs.get(id).ok_or_else(|| ctx(format!("component '{cname}' uses undefined library {id}")))?.clone(),
            ),
        };
        let mut attrs = attr_list(c);
        let mut name = cname.to_string();
        if lib.is_none() {
            name = valid_label(cname);
        } else if let Some(l) = attrs.get_mut("label").filter(|l| !l.is_empty()) {
            *l = valid_label(l);
        }
        comps.push(RawComp { name, lib, loc, attrs });
    }
    let mut wires = vec![];
    for w in elements(n, "wire") {
        let (Some(a), Some(b)) =
            (w.attribute("from").and_then(Loc::parse_pair), w.attribute("to").and_then(Loc::parse_pair))
        else {
            return Err(ctx("malformed wire".into()));
        };
        if a == b {
            continue;
        }
        if a.x != b.x && a.y != b.y {
            return Err(ctx(format!("wire from {a} to {b} is not straight")));
        }
        wires.push((a.min(b), a.max(b)));
    }
    Ok(RawCircuit {
        fixed_size: attrs.get("circuitnamedboxfixedsize").is_some_and(|v| v == "true"),
        name,
        comps,
        wires,
        appearance,
        custom,
    })
}

pub fn parse(text: &str) -> Result<Project, String> {
    let opt = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, opt).map_err(|e| format!("invalid XML: {e}"))?;
    let root = doc.root_element();
    if !root.has_tag_name("project") {
        return Err("not a Logisim project (no <project> element)".into());
    }
    let source = root.attribute("source").unwrap_or("");
    let hc = source.ends_with("-HC");
    let libs: HashMap<String, String> = elements(root, "lib")
        .filter_map(|l| Some((l.attribute("name")?.to_string(), l.attribute("desc")?.to_string())))
        .collect();
    let options = elements(root, "options").next().map(attr_list).unwrap_or_default();
    let opt_num = |k: &str, d: u32| options.get(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    let circuits = elements(root, "circuit").map(|c| read_circuit(c, &libs, hc)).collect::<Result<Vec<_>, _>>()?;
    if circuits.is_empty() {
        return Err("project contains no circuit".into());
    }
    let main_name = elements(root, "main").next().and_then(|m| m.attribute("name"));
    let main = main_name.and_then(|n| circuits.iter().position(|c| c.name == n)).unwrap_or(0);
    Ok(Project {
        version: Version::parse(source),
        holy_cross: hc,
        main,
        sim_limit: opt_num("simlimit", 1000),
        sim_rand: opt_num("simrand", 0),
        gate_undefined_error: options.get("gateUndefined").is_some_and(|v| v == "error"),
        circuits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels() {
        assert_eq!(valid_label("ok_1"), "ok_1");
        assert_eq!(valid_label(" ok "), "ok");
        assert!(valid_label("a  b!").starts_with("a_bNOT_"));
        assert!(valid_label("1").starts_with("L_1_"));
        assert_eq!(valid_label("a b").len(), 3 + 9);
    }
    #[test]
    fn versions() {
        assert_eq!(Version::parse("3.9.0"), Version::release(3, 9, 0));
        assert_eq!(Version::parse("5.1.0dev"), Version(5, 1, 0, false));
        assert_eq!(Version::parse("4.0.0-HC"), Version(4, 0, 0, false));
        assert_eq!(Version::parse("nonsense"), Version(0, 0, 0, true));
        assert!(Version::parse("2.6.4-x") < Version::release(2, 6, 4));
    }
}
