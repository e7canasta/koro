use robo_contracts::geometry::ImageRect;

/// Hierarchical grid cell identifier.
///
/// Bit layout (64 bits):
///   [63..56] grid_id (8 bits) — which grid system
///   [55..52] level    (4 bits) — subdivision level 0..=15
///   [51..0]  quad_path (52 bits, LSB-aligned) — 2-bit quadrants, root-to-leaf
///
/// Each quadrant is one of:
///   0 = top-left, 1 = top-right, 2 = bottom-left, 3 = bottom-right
///
/// Level 0 = the entire image as one cell (quad_path = 0).
/// Level L = 4^L cells, quad_path has 2*L meaningful bits.
///
/// Hierarchy operations are O(1) bit-shifts — no geometry math required.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GridCellId(u64);

const GRID_ID_SHIFT: u32 = 56;
const GRID_ID_MASK: u64 = 0xFF;

const LEVEL_SHIFT: u32 = 52;
const LEVEL_MASK: u64 = 0xF;

const PATH_MASK: u64 = 0x000F_FFFF_FFFF_FFFF;

const QUAD_BITS: u32 = 2;
const QUAD_MASK: u64 = 0x3;
const MAX_QUAD_LEVELS: u32 = (52 / QUAD_BITS) as u32;

impl GridCellId {
    pub const MAX_LEVEL: u8 = 15;

    // ── constructors ──────────────────────────────────────────────

    pub fn new(grid_id: u8, level: u8, quad_path: u64) -> Self {
        assert!(level <= Self::MAX_LEVEL, "level must be <= 15");
        assert!(
            quad_path < (1 << (QUAD_BITS * MAX_QUAD_LEVELS)),
            "quad_path overflow"
        );
        let v = ((grid_id as u64 & GRID_ID_MASK) << GRID_ID_SHIFT)
            | ((level as u64 & LEVEL_MASK) << LEVEL_SHIFT)
            | (quad_path & PATH_MASK);
        Self(v)
    }

    pub fn from_pixel(grid_id: u8, level: u8, px: u32, py: u32, img_w: u32, img_h: u32) -> Self {
        if img_w == 0 || img_h == 0 {
            return Self::new(grid_id, level, 0);
        }
        let mut x0: f64 = 0.0;
        let mut y0: f64 = 0.0;
        let mut x1: f64 = img_w as f64;
        let mut y1: f64 = img_h as f64;

        let mut path: u64 = 0;

        for i in 0..level {
            let mx = (x0 + x1) * 0.5;
            let my = (y0 + y1) * 0.5;
            let px_f = px as f64;
            let py_f = py as f64;

            let quad = if px_f <= mx && py_f <= my {
                x1 = mx;
                y1 = my;
                0u64
            } else if px_f > mx && py_f <= my {
                x0 = mx;
                y1 = my;
                1u64
            } else if px_f <= mx && py_f > my {
                x1 = mx;
                y0 = my;
                2u64
            } else {
                x0 = mx;
                y0 = my;
                3u64
            };

            path |= quad << (2 * i as u32);
        }

        Self::new(grid_id, level, path)
    }

    pub fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let err = || format!("invalid GridCellId: '{}'", s);

        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() != 3 {
            return Err(err());
        }

        let g_part = parts[0].trim();
        let grid_id: u8 = if g_part.starts_with('G') {
            g_part[1..].parse().map_err(|_| err())?
        } else {
            return Err(err());
        };

        let l_part = parts[1].trim();
        let level: u8 = if l_part.starts_with('L') {
            l_part[1..].parse().map_err(|_| err())?
        } else {
            return Err(err());
        };

        if level > Self::MAX_LEVEL {
            return Err(err());
        }

        let digits = parts[2].trim();
        if digits.len() != level as usize {
            return Err(err());
        }

        let mut path: u64 = 0;
        for (i, ch) in digits.chars().enumerate() {
            let q: u64 = match ch {
                '0' => 0,
                '1' => 1,
                '2' => 2,
                '3' => 3,
                _ => return Err(err()),
            };
            path |= q << (2 * i as u32);
        }

        Ok(Self::new(grid_id, level, path))
    }

    // ── decomposition ─────────────────────────────────────────────

    pub fn grid_id(&self) -> u8 {
        ((self.0 >> GRID_ID_SHIFT) & GRID_ID_MASK) as u8
    }

    pub fn level(&self) -> u8 {
        ((self.0 >> LEVEL_SHIFT) & LEVEL_MASK) as u8
    }

    pub fn quad_path(&self) -> u64 {
        self.0 & PATH_MASK
    }

    pub fn raw(&self) -> u64 {
        self.0
    }

    pub fn quadrant_at(&self, level: u8) -> u8 {
        if level == 0 || level > self.level() {
            return 0;
        }
        let shift = 2 * (level as u32 - 1);
        ((self.0 >> shift) & QUAD_MASK) as u8
    }

    // ── hierarchy ─────────────────────────────────────────────────

    pub fn parent(&self) -> Self {
        let lvl = self.level();
        if lvl == 0 {
            return *self;
        }
        let new_level = lvl - 1;
        let path_len = 2 * new_level as u64;
        let new_path = self.quad_path() & ((1 << path_len) - 1);
        Self::new(self.grid_id(), new_level, new_path)
    }

    pub fn children(&self) -> Vec<Self> {
        let lvl = self.level();
        if lvl >= Self::MAX_LEVEL {
            return vec![];
        }
        let new_level = lvl + 1;
        let base_path = self.quad_path();
        let id = self.grid_id();
        (0..4)
            .map(|q| Self::new(id, new_level, base_path | ((q as u64) << (2 * lvl as u32))))
            .collect()
    }

    pub fn sibling(&self, quadrant: u8) -> Self {
        let lvl = self.level();
        if lvl == 0 {
            return *self;
        }
        let q = (quadrant & 0x3) as u64;
        let path_len = 2 * lvl as u32;
        let clear_mask = !(QUAD_MASK << (path_len - QUAD_BITS));
        let new_path = (self.quad_path() & clear_mask) | (q << (path_len - QUAD_BITS));
        Self::new(self.grid_id(), lvl, new_path)
    }

    pub fn is_ancestor_of(&self, other: &Self) -> bool {
        if self.grid_id() != other.grid_id() {
            return false;
        }
        if self.level() > other.level() {
            return false;
        }
        let mask = (1u64 << (2 * self.level() as u64)) - 1;
        (self.quad_path() & mask) == (other.quad_path() & mask)
    }

    // ── geometry ──────────────────────────────────────────────────

    pub fn to_bbox(&self, img_w: u32, img_h: u32) -> ImageRect {
        use robo_contracts::geometry::ImagePoint;

        let mut x0: f64 = 0.0;
        let mut y0: f64 = 0.0;
        let mut x1: f64 = img_w as f64;
        let mut y1: f64 = img_h as f64;

        for lvl in 1..=self.level() {
            let q = self.quadrant_at(lvl);
            let mx = (x0 + x1) * 0.5;
            let my = (y0 + y1) * 0.5;
            match q {
                0 => {
                    x1 = mx;
                    y1 = my;
                }
                1 => {
                    x0 = mx;
                    y1 = my;
                }
                2 => {
                    x1 = mx;
                    y0 = my;
                }
                3 => {
                    x0 = mx;
                    y0 = my;
                }
                _ => unreachable!(),
            }
        }

        ImageRect {
            min: ImagePoint {
                x: x0 as f32,
                y: y0 as f32,
            },
            max: ImagePoint {
                x: x1 as f32,
                y: y1 as f32,
            },
        }
    }

    // ── display ───────────────────────────────────────────────────

    pub fn display(&self) -> String {
        let mut digits = String::with_capacity(self.level() as usize);
        for lvl in 1..=self.level() {
            digits.push((b'0' + self.quadrant_at(lvl)) as char);
        }
        format!("G{}:L{}:{}", self.grid_id(), self.level(), digits)
    }
}

impl std::fmt::Display for GridCellId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display())
    }
}

impl std::fmt::Debug for GridCellId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GridCellId({})", self.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_str_roundtrip() {
        let s = "G0:L3:012";
        let cell = GridCellId::from_str(s).unwrap();
        assert_eq!(cell.grid_id(), 0);
        assert_eq!(cell.level(), 3);
        assert_eq!(cell.quadrant_at(1), 0);
        assert_eq!(cell.quadrant_at(2), 1);
        assert_eq!(cell.quadrant_at(3), 2);
        assert_eq!(cell.display(), s);
    }

    #[test]
    fn test_parent_child() {
        let root = GridCellId::new(0, 0, 0);
        let children = root.children();
        assert_eq!(children.len(), 4);
        for &child in &children {
            assert_eq!(child.level(), 1);
            assert_eq!(child.parent(), root);
            assert!(root.is_ancestor_of(&child));
        }
    }

    #[test]
    fn test_grandchildren() {
        let cell = GridCellId::from_str("G0:L1:0").unwrap();
        let gkids = cell.children();
        assert_eq!(gkids.len(), 4);
        for &gk in &gkids {
            assert_eq!(gk.parent(), cell);
        }
        let root = GridCellId::new(0, 0, 0);
        for &gk in &gkids {
            assert!(root.is_ancestor_of(&gk));
        }
    }

    #[test]
    fn test_sibling() {
        let cell = GridCellId::from_str("G0:L3:012").unwrap();
        let sib = cell.sibling(3);
        assert_eq!(sib.level(), 3);
        assert_eq!(sib.quadrant_at(3), 3);
        assert_eq!(sib.parent(), cell.parent());
        assert_eq!(sib.quadrant_at(1), 0);
        assert_eq!(sib.quadrant_at(2), 1);
    }

    #[test]
    fn test_pixel_roundtrip() {
        let cell = GridCellId::from_pixel(0, 3, 100, 50, 640, 480);
        assert_eq!(cell.level(), 3);
        let bbox = cell.to_bbox(640, 480);
        assert!(100.0 >= bbox.min.x && 100.0 < bbox.max.x);
        assert!(50.0 >= bbox.min.y && 50.0 < bbox.max.y);
    }

    #[test]
    fn test_bbox_consistent() {
        let cell = GridCellId::from_str("G0:L3:012").unwrap();
        let bbox = cell.to_bbox(640, 480);
        assert!((bbox.max.x - bbox.min.x - 80.0).abs() < f32::EPSILON);
        assert!((bbox.max.y - bbox.min.y - 60.0).abs() < f32::EPSILON);
    }
}
