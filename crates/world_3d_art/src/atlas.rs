//! The central stamp circuit sits inside the wider Open Skies counties.
//! No timer or waves. Collect in any order, and use Tab to move the guide.
use bevy::prelude::*;
pub const SITES: [(&str, Vec3); 8] = [
    ("Berry Bend", Vec3::new(0., 38., 35.)),
    ("Lime Orchard", Vec3::new(134., 34., -62.)),
    ("Mint Field", Vec3::new(208., 30., 74.)),
    ("Peach Grove", Vec3::new(165., 44., 175.)),
    ("Toffee Crossing", Vec3::new(0., 35., 198.)),
    ("Citrus Hill", Vec3::new(-154., 42., 119.)),
    ("Rose Field", Vec3::new(-208., 30., -74.)),
    ("North Canal", Vec3::new(0., 35., -198.)),
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Atlas {
    pub target: usize,
    stamps: u8,
    last: usize,
    flash: f32,
}

impl Atlas {
    pub fn count(&self) -> usize {
        self.stamps.count_ones() as usize
    }

    pub fn found(&self, i: usize) -> bool {
        self.stamps & (1 << i) != 0
    }

    pub fn cycle(&mut self) {
        for _ in 0..SITES.len() {
            self.target = (self.target + 1) % SITES.len();
            if !self.found(self.target) {
                return;
            }
        }
    }

    pub(crate) fn visit(&mut self, pos: Vec3, dt: f32) {
        self.flash = (self.flash - dt).max(0.);
        for (i, (_, spot)) in SITES.iter().enumerate() {
            if !self.found(i) && pos.distance_squared(*spot) <= 13. * 13. {
                self.stamps |= 1 << i;
                self.last = i;
                self.flash = 2.25;
                if self.target == i {
                    self.cycle();
                }
            }
        }
    }

    pub(crate) fn label(&self, pos: Vec3) -> String {
        if self.flash > 0. {
            return format!("Stamped   {}", SITES[self.last].0);
        }
        let (spot, mark) = SITES[self.target];
        format!(
            "{}    {:.0} m    Gate {:.0} m",
            spot,
            pos.distance(mark),
            mark.y
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_landmarks_have_clearance_and_stamp_in_any_order() {
        let mut map = Atlas::default();
        for (n, i) in [7, 1, 6, 5, 2, 3, 0, 4].into_iter().enumerate() {
            let pos = SITES[i].1;
            assert!(pos.y - crate::battlefield::elevation(pos.x, pos.z) > 13.);
            map.visit(pos + Vec3::Y * 14., 0.02);
            assert_eq!(map.count(), n);
            map.visit(pos, 0.02);
            map.visit(pos, 0.02);
            assert_eq!(map.count(), n + 1);
            map.cycle();
            assert!(map.count() == 8 || !map.found(map.target));
        }
    }
}
