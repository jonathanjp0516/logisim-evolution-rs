//! Grid locations and the four facings.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Loc {
    pub x: i32,
    pub y: i32,
}

pub const fn loc(x: i32, y: i32) -> Loc {
    Loc { x, y }
}

impl fmt::Display for Loc {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({},{})", self.x, self.y)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Facing {
    East,
    North,
    West,
    South,
}

impl Facing {
    pub fn parse(s: &str) -> Option<Facing> {
        Some(match s {
            "east" => Facing::East,
            "north" => Facing::North,
            "west" => Facing::West,
            "south" => Facing::South,
            _ => return None,
        })
    }
    fn quarter_turns(self) -> i32 {
        self as i32
    }
    pub fn reverse(self) -> Facing {
        match self {
            Facing::East => Facing::West,
            Facing::North => Facing::South,
            Facing::West => Facing::East,
            Facing::South => Facing::North,
        }
    }
    pub fn vertical(self) -> bool {
        matches!(self, Facing::North | Facing::South)
    }
}

impl Loc {
    /// Rounds towards zero onto the 5-pixel half grid, as the editor does.
    pub fn snapped(x: i32, y: i32) -> Loc {
        loc(x / 5 * 5, y / 5 * 5)
    }
    pub fn parse_pair(s: &str) -> Option<Loc> {
        let s = s.trim();
        let s = s.strip_prefix('(').and_then(|s| s.strip_suffix(')')).unwrap_or(s);
        let (x, y) = s.split_once(',').or_else(|| s.split_once(char::is_whitespace))?;
        Some(Loc::snapped(x.trim().parse().ok()?, y.trim().parse().ok()?))
    }
    pub fn add(self, o: Loc) -> Loc {
        loc(self.x + o.x, self.y + o.y)
    }
    /// Moves `dist` along `dir` and `right` to its right-hand side.
    pub fn step(self, dir: Facing, dist: i32, right: i32) -> Loc {
        self.add(match dir {
            Facing::East => loc(dist, right),
            Facing::West => loc(-dist, -right),
            Facing::South => loc(-right, dist),
            Facing::North => loc(right, -dist),
        })
    }
    /// Rotates about the origin by the angle that turns `from` into `to`.
    pub fn rotate(self, from: Facing, to: Facing) -> Loc {
        match (to.quarter_turns() - from.quarter_turns()).rem_euclid(4) {
            0 => self,
            1 => loc(self.y, -self.x),
            2 => loc(-self.x, -self.y),
            _ => loc(-self.y, self.x),
        }
    }
}
