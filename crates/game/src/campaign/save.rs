//! A checkpoint is a safe screen, never a partially simulated dogfight.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Resource, Default)]
pub(super) struct Book {
    pub saved: Option<Snapshot>,
    path: Option<PathBuf>,
}
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Snapshot {
    version: u8,
    pub next: Phase,
    pub chapter: usize,
    medals: [u8; 3],
    score: u64,
    rings: usize,
    pops: usize,
    earned: u32,
    cash: f32,
    holdings: [u32; 6],
    prices: [f32; 6],
    basis: [f32; 6],
    pnl: f32,
    tier: u32,
    weapon: usize,
    calibration: f64,
    tea: u32,
    sugar: f32,
    snack: bool,
}
impl Snapshot {
    pub(super) fn capture(j: &Journey) -> Self {
        let c = &j.c;
        Self {
            version: 1,
            next: c.phase,
            chapter: c.chapter,
            medals: c.medals,
            score: c.score,
            rings: c.rings,
            pops: c.pops,
            earned: c.earned,
            cash: j.market.cash,
            holdings: j.market.holdings,
            basis: j.market.avg_cost,
            pnl: j.market.realized_pnl,
            prices: std::array::from_fn(|i| j.market.commodities[i].price),
            tier: j.combat.weapon_tier,
            weapon: CandyWeapon::ALL
                .iter()
                .position(|w| *w == j.combat.equipped_weapon)
                .unwrap_or(0),
            calibration: j.combat.judge_offset_secs,
            tea: j.health.bitter_tea_doses,
            sugar: j.sugar.0,
            snack: j.market.packed_snack,
        }
    }
    fn valid(&self) -> bool {
        self.version == 1
            && self.chapter < ROUTES.len()
            && matches!(
                self.next,
                Phase::Brief | Phase::Market | Phase::Duel | Phase::Victory
            )
            && self.weapon < CandyWeapon::ALL.len()
            && (1..=4).contains(&self.tier)
            && self.calibration.abs() <= 0.16
            && self.tea <= 100
            && (0.0..1.).contains(&self.sugar)
            && self.rings <= 9
            && self.pops <= 5
            && self.score <= 1_000_000_000
            && self.earned <= 1_000_000
            && (0.0..=1e12).contains(&self.cash)
            && self.pnl.abs() <= 1e12
            && self.holdings.iter().all(|n| *n <= 100_000_000)
            && self.prices.iter().all(|v| (2.5..=2500.).contains(v))
            && self.basis.iter().all(|v| (0.0..=2600.).contains(v))
            && self.medals.iter().all(|&n| n <= 3)
    }
    pub(super) fn restore(&self, j: &mut Journey) {
        let c = &mut j.c;
        c.route(self.chapter);
        c.phase = self.next;
        c.medals = self.medals;
        c.score = self.score;
        if self.next != Phase::Brief {
            c.rings = self.rings;
            c.pops = self.pops;
            c.points = self.rings + self.pops;
            c.earned = self.earned;
        }
        *j.market = default();
        j.market.cash = self.cash;
        j.market.holdings = self.holdings;
        j.market.avg_cost = self.basis;
        j.market.realized_pnl = self.pnl;
        j.market.packed_snack = self.snack;
        for (stock, price) in j.market.commodities.iter_mut().zip(self.prices) {
            stock.price = price;
            stock.prev_price = price;
            stock.history.push_back(price);
        }
        *j.combat = default();
        j.combat.weapon_tier = self.tier;
        j.combat.equipped_weapon = CandyWeapon::ALL[self.weapon];
        j.combat.judge_offset_secs = self.calibration;
        j.health.reset(&mut j.sugar);
        j.sugar.0 = self.sugar;
        j.health.band = GlycemicBand::from_level(self.sugar);
        j.health.bitter_tea_doses = self.tea;
    }
}

fn path() -> Option<PathBuf> {
    use std::env::var_os;
    if let Some(dir) = var_os("PATCH_CAMPAIGN_TEST") {
        return Some(PathBuf::from(dir).join("test-progress.json"));
    }
    if var_os("PATCH_CAPTURE_DIR").is_some() || var_os("PATCH_SOAK_LOOPS").is_some() {
        return None;
    }
    let base = if cfg!(target_os = "macos") {
        PathBuf::from(var_os("HOME")?).join("Library/Application Support")
    } else if cfg!(windows) {
        PathBuf::from(var_os("APPDATA")?)
    } else {
        var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?
    };
    Some(base.join("GalactoseGalore").join("courier-v1.json"))
}
fn read(path: &Path) -> Option<Snapshot> {
    if fs::metadata(path).ok()?.len() > 32768 {
        return None;
    }
    serde_json::from_slice::<Snapshot>(&fs::read(path).ok()?)
        .ok()
        .filter(Snapshot::valid)
}
pub(super) fn load(mut book: ResMut<Book>, mut menu: ResMut<CampaignMenu>) {
    book.path = path();
    book.saved = book.path.as_deref().and_then(read);
    menu.saved = book
        .saved
        .as_ref()
        .is_some_and(|s| s.next != Phase::Victory);
}

impl Book {
    pub fn commit(&mut self, s: Snapshot) -> bool {
        let valid = s.valid();
        if !valid {
            warn!("Rejected invalid campaign checkpoint");
            return false;
        }
        self.saved = Some(s);
        let Some(path) = &self.path else {
            return false;
        };
        let save = || -> io::Result<()> {
            use io::Write;
            fs::create_dir_all(path.parent().unwrap())?;
            let tmp = path.with_extension("json.tmp");
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&serde_json::to_vec(&self.saved).map_err(io::Error::other)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(tmp, path)
        };
        if let Err(e) = save() {
            warn!("Could not save campaign checkpoint: {e}");
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_trade_and_upgrades_round_trip_and_damage_is_rejected() {
        let root = std::env::temp_dir().join(format!("gg-checkpoint-{}", std::process::id()));
        let path = root.join("test.json");
        let mut book = Book {
            path: Some(path.clone()),
            saved: None,
        };
        let mut data = Snapshot {
            version: 1,
            next: Phase::Duel,
            chapter: 1,
            medals: [2, 0, 0],
            score: 2400,
            rings: 4,
            pops: 2,
            earned: 210,
            cash: 442.25,
            holdings: [3, 0, 0, 0, 0, 0],
            prices: [12.; 6],
            basis: [12.; 6],
            pnl: 14.,
            tier: 2,
            weapon: 2,
            calibration: 0.03,
            tea: 2,
            sugar: 0.14,
            snack: true,
        };
        assert!(book.commit(data.clone()));
        let s = read(&path).unwrap();
        assert_eq!(s.tier, 2);
        assert!(s.snack);
        assert_eq!(s.holdings[0], 3);
        assert_eq!(s.next, Phase::Duel);
        data.chapter = 99;
        assert!(!book.commit(data));
        assert_eq!(read(&path).unwrap().chapter, 1);
        fs::write(&path, b"{").unwrap();
        assert!(read(&path).is_none());
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
