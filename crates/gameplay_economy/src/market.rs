//! Candy Trading Stock Market ("The Confectionery Board").
//!
//! Live commodities exchange that reacts directly to player warfare,
//! gingerbread infrastructure collapse (`GingerbreadDestroyedEvent`),
//! rhythm combat victories, and blood-sugar crises.

use std::collections::VecDeque;

use bevy::prelude::*;
use shared_core::{
    config::DEMO_SEED, BloodSugarLevel, DialogueActive, GameMode, GingerbreadDestroyedEvent,
    NarrativeCue,
};

use crate::diabetes::{
    DiabetesState, RestartRunRequested, SugarReliefEvent, SugarSpikeEvent, BITTER_TEA_RELIEF,
};
use crate::rng::SeededRng;

/// Fixed simulation cadence for live price updates.
pub const MARKET_TICK_SECS: f32 = 0.5;
/// Rolling history window for sparkline visualization.
pub const HISTORY_CAP: usize = 48;
pub const STARTING_CASH: f32 = 1000.0;
pub const MIN_PRICE: f32 = 2.5;
pub const MAX_PRICE: f32 = 2500.0;
/// Percentage drop from open (or single shock) required to broadcast `NarrativeCue::MarketCrash`.
pub const CRASH_CUE_DROP_PCT: f32 = 12.0;
/// Street candy cost and glycemic/combat effects.
pub const SURPLUS_CANDY_COST: f32 = 12.0;
pub const SURPLUS_CANDY_SUGAR_SPIKE: f32 = 0.16;

/// All six listed candy commodities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommodityId {
    Gngr = 0,
    Sour = 1,
    Gumy = 2,
    Fudg = 3,
    Fizz = 4,
    Insl = 5,
}

impl CommodityId {
    pub const ALL: [CommodityId; 6] = [
        Self::Gngr,
        Self::Sour,
        Self::Gumy,
        Self::Fudg,
        Self::Fizz,
        Self::Insl,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn ticker(self) -> &'static str {
        match self {
            Self::Gngr => "GNGR",
            Self::Sour => "SOUR",
            Self::Gumy => "GLAZ",
            Self::Fudg => "LICR",
            Self::Fizz => "BLUE",
            Self::Insl => "INSL",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Gngr => "Gingerbread Futures",
            Self::Sour => "Sour Line Labor",
            Self::Gumy => "Glaze Holdings",
            Self::Fudg => "Licorice Bonds",
            Self::Fizz => "Blue Raspberry Index",
            Self::Insl => "Bitter Tea & Insulin",
        }
    }

    pub const fn sector(self) -> &'static str {
        match self {
            Self::Gngr => "Housing",
            Self::Sour => "Labor",
            Self::Gumy => "Warfare",
            Self::Fudg => "Safe Haven",
            Self::Fizz => "Targeted Color",
            Self::Insl => "Medical",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Commodity {
    pub id: CommodityId,
    pub base_price: f32,
    pub open_price: f32,
    pub prev_price: f32,
    pub price: f32,
    pub momentum: f32,
    pub volatility: f32,
    pub history: VecDeque<f32>,
}

impl Commodity {
    fn new(id: CommodityId, base_price: f32, volatility: f32) -> Self {
        let mut history = VecDeque::with_capacity(HISTORY_CAP);
        for _ in 0..16 {
            history.push_back(base_price);
        }
        Self {
            id,
            base_price,
            open_price: base_price,
            prev_price: base_price,
            price: base_price,
            momentum: 0.0,
            volatility,
            history,
        }
    }

    /// Percent change since session open (e.g. `-18.5` for -18.5%).
    pub fn pct_from_open(&self) -> f32 {
        if self.open_price <= 0.0 {
            return 0.0;
        }
        ((self.price - self.open_price) / self.open_price) * 100.0
    }

    /// Percent change since the previous tick.
    pub fn pct_last_tick(&self) -> f32 {
        if self.prev_price <= 0.0 {
            return 0.0;
        }
        ((self.price - self.prev_price) / self.prev_price) * 100.0
    }

    fn record_price(&mut self, next_price: f32) {
        self.prev_price = self.price;
        self.price = next_price.clamp(MIN_PRICE, MAX_PRICE);
        if self.history.len() >= HISTORY_CAP {
            self.history.pop_front();
        }
        self.history.push_back(self.price);
    }

    /// Apply an immediate fractional shock (e.g. `-0.18` for an 18% drop).
    pub fn apply_shock(&mut self, fractional_delta: f32) {
        let target = self.price * (1.0 + fractional_delta);
        self.momentum = (self.momentum + fractional_delta * 0.45).clamp(-0.25, 0.25);
        self.record_price(target);
    }
}

/// Player or UI trading order.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketOrderEvent {
    Buy { index: usize, qty: u32 },
    Sell { index: usize, qty: u32 },
    ConsumeSurplusCandy,
    RedeemBitterTea,
}

/// Notification sent to rhythm combat when the player snacks on surplus candy for shield recovery.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CandySnackBuffEvent {
    pub shield_restore: f32,
}

/// Complete state of the Confectionery Board exchange and the player's portfolio.
#[derive(Resource, Debug, Clone)]
pub struct CandyMarket {
    pub commodities: [Commodity; 6],
    pub selected: usize,
    pub cash: f32,
    pub holdings: [u32; 6],
    pub avg_cost: [f32; 6],
    pub realized_pnl: f32,
    pub tick_accum: f32,
    pub tick_count: u64,
    pub rng: SeededRng,
    pub headlines: VecDeque<String>,
    pub terminal_open: bool,
    /// One snack can be packed at the exchange for the next encounter.
    pub packed_snack: bool,
    pub status_note: String,
    pub crash_cooldown: f32,
    pub houses_destroyed: u32,
}

impl Default for CandyMarket {
    fn default() -> Self {
        Self::new(DEMO_SEED)
    }
}

impl CandyMarket {
    pub fn new(seed: u64) -> Self {
        let commodities = [
            Commodity::new(CommodityId::Gngr, 142.0, 0.022),
            Commodity::new(CommodityId::Sour, 68.5, 0.028),
            Commodity::new(CommodityId::Gumy, 114.0, 0.032),
            Commodity::new(CommodityId::Fudg, 95.0, 0.006),
            Commodity::new(CommodityId::Fizz, 54.0, 0.026),
            Commodity::new(CommodityId::Insl, 76.0, 0.018),
        ];
        let mut headlines = VecDeque::with_capacity(6);
        headlines.push_back(
            "BELL OPEN: Sour Patch Guild shifts begin at Big Sugar Refinery No. 2.".to_string(),
        );
        headlines.push_back("GNGR holds steady on Wafer Street frosted-gable permits.".to_string());

        let mut market = Self {
            commodities,
            selected: 0,
            cash: STARTING_CASH,
            holdings: [0; 6],
            avg_cost: [0.0; 6],
            realized_pnl: 0.0,
            tick_accum: 0.0,
            tick_count: 0,
            rng: SeededRng::new(seed),
            headlines,
            terminal_open: false,
            packed_snack: false,
            status_note: "B: Buy 1 | X: Buy 5 | V: Sell 1 | I: Bitter Tea".to_string(),
            crash_cooldown: 0.0,
            houses_destroyed: 0,
        };
        // Pre-seed a few calm ticks so sparklines have natural shape on frame 1.
        for _ in 0..10 {
            market.step_tick();
        }
        for c in &mut market.commodities {
            c.open_price = c.price;
        }
        market
    }

    pub fn reset(&mut self, seed: u64) {
        let was_open = self.terminal_open;
        *self = Self::new(seed);
        self.terminal_open = was_open;
    }

    pub fn push_headline(&mut self, line: impl Into<String>) {
        if self.headlines.len() >= 5 {
            self.headlines.pop_front();
        }
        self.headlines.push_back(line.into());
    }

    pub fn latest_headline(&self) -> &str {
        self.headlines
            .back()
            .map(String::as_str)
            .unwrap_or("Board quiet.")
    }

    pub fn holdings_value(&self) -> f32 {
        self.commodities
            .iter()
            .enumerate()
            .map(|(i, c)| c.price * self.holdings[i] as f32)
            .sum()
    }

    pub fn net_worth(&self) -> f32 {
        self.cash + self.holdings_value()
    }

    pub fn unrealized_pnl(&self) -> f32 {
        self.commodities
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let qty = self.holdings[i] as f32;
                if qty > 0.0 {
                    (c.price - self.avg_cost[i]) * qty
                } else {
                    0.0
                }
            })
            .sum()
    }

    pub fn buy(&mut self, index: usize, qty: u32) -> Result<f32, &'static str> {
        if index >= self.commodities.len() || qty == 0 {
            return Err("Invalid order");
        }
        let price = self.commodities[index].price;
        let total = price * qty as f32;
        if self.cash + 1e-4 < total {
            return Err("Not enough cash");
        }
        let prev_qty = self.holdings[index] as f32;
        let new_qty = prev_qty + qty as f32;
        self.avg_cost[index] = ((self.avg_cost[index] * prev_qty) + total) / new_qty;
        self.holdings[index] += qty;
        self.cash = (self.cash - total).max(0.0);
        // Large buys give tiny upward order-book pressure.
        self.commodities[index].momentum =
            (self.commodities[index].momentum + 0.0025 * (qty as f32).min(10.0)).clamp(-0.25, 0.25);
        self.status_note = format!(
            "Bought {} {} @ ${:.2}",
            qty,
            self.commodities[index].id.ticker(),
            price
        );
        Ok(total)
    }

    pub fn sell(&mut self, index: usize, qty: u32) -> Result<f32, &'static str> {
        if index >= self.commodities.len() || qty == 0 {
            return Err("Invalid order");
        }
        if self.holdings[index] < qty {
            return Err("Not enough shares");
        }
        let price = self.commodities[index].price;
        let proceeds = price * qty as f32;
        self.realized_pnl += (price - self.avg_cost[index]) * qty as f32;
        self.holdings[index] -= qty;
        if self.holdings[index] == 0 {
            self.avg_cost[index] = 0.0;
        }
        self.cash += proceeds;
        self.commodities[index].momentum =
            (self.commodities[index].momentum - 0.0025 * (qty as f32).min(10.0)).clamp(-0.25, 0.25);
        self.status_note = format!(
            "Sold {} {} @ ${:.2}",
            qty,
            self.commodities[index].id.ticker(),
            price
        );
        Ok(proceeds)
    }

    /// Advance one deterministic market tick (mean-reversion + momentum + noise + cross-links).
    pub fn step_tick(&mut self) {
        self.tick_count += 1;

        // Capture prior moves for simple cross-sector contagion.
        let gngr_mom = self.commodities[CommodityId::Gngr.index()].momentum;
        let gumy_mom = self.commodities[CommodityId::Gumy.index()].momentum;

        for idx in 0..self.commodities.len() {
            let noise = self.rng.next_bell_f32() * 0.5; // ~[-1, 1] bell curve
            let c = &mut self.commodities[idx];

            // Gentle pull toward base_price so prices stay lively without exploding to infinity.
            let pull = ((c.base_price - c.price) / c.base_price) * 0.018;
            let cross = match c.id {
                CommodityId::Fudg => -(gngr_mom + gumy_mom) * 0.10, // safe haven moves opposite
                CommodityId::Sour => gngr_mom * 0.08,               // guild feels housing slump
                CommodityId::Fizz => -gumy_mom * 0.06, // munitions spike during warfare
                _ => 0.0,
            };

            let step_return =
                (pull + c.momentum * 0.35 + cross + noise * c.volatility).clamp(-0.14, 0.14);
            c.momentum = (c.momentum * 0.72 + step_return * 0.28).clamp(-0.25, 0.25);
            let next_price = c.price * (1.0 + step_return);
            c.record_price(next_price);
        }
    }

    /// React to a gingerbread house collapsing in the world.
    pub fn apply_gingerbread_destruction(&mut self) -> Option<NarrativeCue> {
        self.houses_destroyed += 1;
        let drop = 0.15 + self.rng.next_f32() * 0.07; // 15% - 22% hit
        self.commodities[CommodityId::Gngr.index()].apply_shock(-drop);
        self.commodities[CommodityId::Sour.index()].apply_shock(-0.05);
        self.commodities[CommodityId::Fizz.index()].apply_shock(0.06);
        self.commodities[CommodityId::Fudg.index()].apply_shock(0.04);

        let pct = self.commodities[CommodityId::Gngr.index()].pct_from_open();
        let drop_mag = (drop * 100.0).max(-pct);

        let headline = match self.houses_destroyed % 3 {
            1 => format!(
                "FLASH: Frosting laser cuts Wafer Street block -- GNGR plunges {:.1}%!",
                drop * 100.0
            ),
            2 => format!(
                "WIRE: Icing insurers halt Gumdrop Flats claims (GNGR {:.1}%).",
                pct
            ),
            _ => format!(
                "ALERT: Refinery No. 2 trucks rerouted around rubble -- LICR flat, GNGR {:.1}%.",
                pct
            ),
        };
        self.push_headline(headline);

        if drop_mag >= CRASH_CUE_DROP_PCT && self.crash_cooldown <= 0.0 {
            self.crash_cooldown = 8.0;
            Some(NarrativeCue::MarketCrash {
                commodity: CommodityId::Gngr.name().to_string(),
                percent_drop: drop_mag,
            })
        } else {
            None
        }
    }

    /// React when the Glaze targets a candy color as "impure".
    pub fn apply_color_targeting(&mut self, color_label: &str) {
        self.commodities[CommodityId::Fizz.index()].apply_shock(-0.11);
        self.commodities[CommodityId::Sour.index()].apply_shock(-0.06);
        self.commodities[CommodityId::Gumy.index()].apply_shock(0.05);
        self.push_headline(format!(
            "GLAZE LEAFLET: {color_label} ruled 'incorrect' -- BLUE slips 11%, kids hold the line."
        ));
    }

    /// React to a World 1 Glazer alien being blasted out of the sky in rhythm combat.
    pub fn apply_alien_defeated(&mut self, alien_name: &str, bounty: f32) {
        self.cash += bounty;
        self.commodities[CommodityId::Gumy.index()].apply_shock(-0.14);
        self.commodities[CommodityId::Sour.index()].apply_shock(0.09);
        self.commodities[CommodityId::Fizz.index()].apply_shock(0.14);
        self.push_headline(format!(
            "COMBAT WIRE: {alien_name} blasted (+${bounty:.0}) -- GLAZ drops, BLUE & SOUR rally!"
        ));
        self.status_note = format!("Candy salvage +${bounty:.0}");
    }

    /// React to a blood-sugar crisis warning (Bitter Tea & Insulin bids surge).
    pub fn apply_sugar_panic(&mut self) {
        self.commodities[CommodityId::Insl.index()].apply_shock(0.10);
        self.push_headline("PHARMA DESK: Heavy sugar fallout pushes INSL bids up 10%.".to_string());
    }

    /// Deterministic showcase crash for `DemoMoment::MarketCrash`.
    pub fn trigger_demo_crash(&mut self) -> NarrativeCue {
        // Give the player a visible GNGR position if empty so the crash feels personal.
        if self.holdings[CommodityId::Gngr.index()] == 0 && self.cash >= 300.0 {
            let _ = self.buy(CommodityId::Gngr.index(), 2);
        }
        self.commodities[CommodityId::Gngr.index()].apply_shock(-0.38);
        self.commodities[CommodityId::Fizz.index()].apply_shock(-0.22);
        self.commodities[CommodityId::Gumy.index()].apply_shock(-0.16);
        self.commodities[CommodityId::Sour.index()].apply_shock(-0.12);
        self.commodities[CommodityId::Fudg.index()].apply_shock(0.01);
        self.commodities[CommodityId::Insl.index()].apply_shock(0.18);

        let drop_pct = (-self.commodities[CommodityId::Gngr.index()].pct_from_open()).max(38.0);
        self.push_headline(format!(
            "MARKET HALT: GNGR -{drop_pct:.1}% & Blue Raspberry -22% after Glaze frosting raids!"
        ));
        self.push_headline(
            "SOUR LINE: Monday wage cuts hit Blue & Green first -- INSL (Bitter Tea) jumps 18%."
                .to_string(),
        );
        self.terminal_open = true;
        self.crash_cooldown = 10.0;

        NarrativeCue::MarketCrash {
            commodity: CommodityId::Gngr.name().to_string(),
            percent_drop: drop_pct,
        }
    }
}

pub struct MarketPlugin;

impl Plugin for MarketPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<MarketOrderEvent>()
            .add_message::<CandySnackBuffEvent>()
            .init_resource::<CandyMarket>()
            .add_systems(
                Update,
                (
                    market_tick_system,
                    market_world_reaction_system,
                    market_keyboard_system
                        .run_if(crate::market_enabled)
                        .run_if(crate::hotkeys_enabled),
                    process_market_orders_system.run_if(crate::market_enabled),
                    market_restart_system,
                )
                    .chain()
                    .in_set(crate::Stage::Board)
                    .in_set(crate::EconomyUpdate)
                    .run_if(crate::economy_enabled),
            );
    }
}

fn market_tick_system(
    time: Res<Time>,
    dialogue: Res<DialogueActive>,
    diabetes: Res<DiabetesState>,
    mut market: ResMut<CandyMarket>,
) {
    let dt = time.delta_secs();
    if market.crash_cooldown > 0.0 {
        market.crash_cooldown = (market.crash_cooldown - dt).max(0.0);
    }
    if dialogue.0 || diabetes.is_game_over() {
        return;
    }

    market.tick_accum += dt;
    while market.tick_accum >= MARKET_TICK_SECS {
        market.tick_accum -= MARKET_TICK_SECS;
        market.step_tick();
    }
}

fn market_world_reaction_system(
    mut collapsed: MessageReader<GingerbreadDestroyedEvent>,
    // Reading and writing the same message type in one system needs a
    // ParamSet in Bevy 0.20 (otherwise B0002 panics at startup).
    mut cues: ParamSet<(MessageReader<NarrativeCue>, MessageWriter<NarrativeCue>)>,
    mut market: ResMut<CandyMarket>,
) {
    let saw_sugar_panic = cues
        .p0()
        .read()
        .any(|cue| matches!(cue, NarrativeCue::SugarCritical));
    if saw_sugar_panic {
        market.apply_sugar_panic();
    }

    let collapse_count = collapsed.read().count();
    for _ in 0..collapse_count {
        if let Some(crash_cue) = market.apply_gingerbread_destruction() {
            cues.p1().write(crash_cue);
        }
    }
}

fn market_keyboard_system(
    host: Option<Res<crate::DemoOnlyEconomy>>,
    mode: Res<GameMode>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    dialogue: Res<DialogueActive>,
    diabetes: Res<DiabetesState>,
    mut market: ResMut<CandyMarket>,
    mut orders: MessageWriter<MarketOrderEvent>,
) {
    if dialogue.0 || diabetes.is_game_over() {
        return;
    }
    let Some(keys) = keys else { return };

    if crate::activity(host.as_deref(), *mode).is_none() && keys.just_pressed(KeyCode::KeyM) {
        market.terminal_open = !market.terminal_open;
    }

    // Quick survival actions available even when the market ledger is collapsed.
    if keys.just_pressed(KeyCode::KeyI) {
        orders.write(MarketOrderEvent::RedeemBitterTea);
    }
    if keys.just_pressed(KeyCode::KeyC) {
        orders.write(MarketOrderEvent::ConsumeSurplusCandy);
    }

    if !market.terminal_open {
        return;
    }

    if keys.just_pressed(KeyCode::ArrowUp) {
        market.selected = (market.selected + 5) % 6;
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        market.selected = (market.selected + 1) % 6;
    }
    let digit_keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ];
    for (idx, key) in digit_keys.into_iter().enumerate() {
        if keys.just_pressed(key) {
            market.selected = idx;
        }
    }

    if keys.just_pressed(KeyCode::KeyB) {
        orders.write(MarketOrderEvent::Buy {
            index: market.selected,
            qty: 1,
        });
    }
    if keys.just_pressed(KeyCode::KeyX) {
        orders.write(MarketOrderEvent::Buy {
            index: market.selected,
            qty: 5,
        });
    }
    if keys.just_pressed(KeyCode::KeyV) {
        orders.write(MarketOrderEvent::Sell {
            index: market.selected,
            qty: 1,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn process_market_orders_system(
    host: Option<Res<crate::DemoOnlyEconomy>>,
    mode: Res<GameMode>,
    mut orders: MessageReader<MarketOrderEvent>,
    mut market: ResMut<CandyMarket>,
    mut diabetes: ResMut<DiabetesState>,
    sugar: Res<BloodSugarLevel>,
    mut spikes: MessageWriter<SugarSpikeEvent>,
    mut reliefs: MessageWriter<SugarReliefEvent>,
    mut snack_buffs: MessageWriter<CandySnackBuffEvent>,
) {
    for order in orders.read().copied() {
        match order {
            MarketOrderEvent::Buy { index, qty } => {
                if let Err(err) = market.buy(index, qty) {
                    market.status_note = err.to_string();
                }
            }
            MarketOrderEvent::Sell { index, qty } => {
                if let Err(err) = market.sell(index, qty) {
                    market.status_note = err.to_string();
                }
            }
            MarketOrderEvent::ConsumeSurplusCandy => {
                if crate::activity(host.as_deref(), *mode).is_some() {
                    if market.packed_snack {
                        market.status_note = "Snack packed. Next shield gets +25.".into();
                        continue;
                    }
                    if market.cash < SURPLUS_CANDY_COST {
                        market.status_note = "A snack costs $12.".into();
                        continue;
                    }
                    market.cash -= SURPLUS_CANDY_COST;
                    market.packed_snack = true;
                    market.status_note =
                        "Snack packed. +25 shield next battle, +16% sugar now.".into();
                    spikes.write(SugarSpikeEvent {
                        amount: SURPLUS_CANDY_SUGAR_SPIKE,
                        cause: "Candy from the exchange".into(),
                    });
                    continue;
                }
                if market.cash >= SURPLUS_CANDY_COST {
                    market.cash -= SURPLUS_CANDY_COST;
                }
                spikes.write(SugarSpikeEvent {
                    amount: SURPLUS_CANDY_SUGAR_SPIKE,
                    cause: "Surplus street candy snack".to_string(),
                });
                snack_buffs.write(CandySnackBuffEvent {
                    shield_restore: 25.0,
                });
                market.status_note =
                    "Ate surplus candy: +25 shield, +50 mg/dL blood sugar!".to_string();
            }
            MarketOrderEvent::RedeemBitterTea => {
                if sugar.0 <= 0.08 && diabetes.bitter_tea_doses == 0 {
                    market.status_note = "Blood sugar is already steady.".to_string();
                    continue;
                }
                let insl_idx = CommodityId::Insl.index();
                if diabetes.bitter_tea_doses > 0 {
                    diabetes.bitter_tea_doses -= 1;
                    reliefs.write(SugarReliefEvent {
                        amount: BITTER_TEA_RELIEF,
                        source: "Bitter Tea dose".to_string(),
                    });
                    market.status_note = format!(
                        "Drank Bitter Tea ({} doses left).",
                        diabetes.bitter_tea_doses
                    );
                } else if market.holdings[insl_idx] > 0 {
                    market.holdings[insl_idx] -= 1;
                    if market.holdings[insl_idx] == 0 {
                        market.avg_cost[insl_idx] = 0.0;
                    }
                    reliefs.write(SugarReliefEvent {
                        amount: BITTER_TEA_RELIEF,
                        source: "Redeemed INSL share".to_string(),
                    });
                    market.status_note = "Redeemed 1 INSL share for Bitter Tea relief.".to_string();
                } else if market.cash >= market.commodities[insl_idx].price {
                    let cost = market.commodities[insl_idx].price;
                    market.cash -= cost;
                    reliefs.write(SugarReliefEvent {
                        amount: BITTER_TEA_RELIEF,
                        source: "Emergency INSL purchase".to_string(),
                    });
                    market.status_note = format!("Bought emergency Bitter Tea @ ${cost:.2}.");
                } else {
                    market.status_note =
                        "No Bitter Tea doses and not enough cash for INSL!".to_string();
                }
            }
        }
    }
}

fn market_restart_system(
    mut restarts: MessageReader<RestartRunRequested>,
    mode: Res<GameMode>,
    mut market: ResMut<CandyMarket>,
) {
    if restarts.read().next().is_some() {
        let seed = if *mode == GameMode::Demo {
            DEMO_SEED
        } else {
            DEMO_SEED.wrapping_add(market.tick_count + 17)
        };
        market.reset(seed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buy_sell_updates_cash_holdings_and_pnl() {
        let mut market = CandyMarket::new(DEMO_SEED);
        let idx = CommodityId::Sour.index();
        let buy_price = market.commodities[idx].price;

        let spent = market.buy(idx, 3).expect("buy 3 SOUR");
        assert!((spent - buy_price * 3.0).abs() < 1e-3);
        assert_eq!(market.holdings[idx], 3);
        assert!((market.cash - (STARTING_CASH - spent)).abs() < 1e-3);
        assert!((market.net_worth() - STARTING_CASH).abs() < 1e-2);

        // Simulate rally and sell 2 shares.
        market.commodities[idx].price = buy_price + 10.0;
        let proceeds = market.sell(idx, 2).expect("sell 2 SOUR");
        assert!((proceeds - (buy_price + 10.0) * 2.0).abs() < 1e-3);
        assert_eq!(market.holdings[idx], 1);
        assert!((market.realized_pnl - 20.0).abs() < 1e-2);
        assert!((market.unrealized_pnl() - 10.0).abs() < 1e-2);
    }

    #[test]
    fn cannot_buy_without_cash_or_sell_unowned() {
        let mut market = CandyMarket::new(DEMO_SEED);
        assert!(market.buy(CommodityId::Gngr.index(), 999).is_err());
        assert!(market.sell(CommodityId::Gngr.index(), 1).is_err());
    }

    #[test]
    fn gingerbread_destruction_crashes_gngr_and_emits_crash_cue() {
        let mut market = CandyMarket::new(DEMO_SEED);
        let before_gngr = market.commodities[CommodityId::Gngr.index()].price;
        let before_fudg = market.commodities[CommodityId::Fudg.index()].price;

        let cue = market.apply_gingerbread_destruction();
        let after_gngr = market.commodities[CommodityId::Gngr.index()].price;
        let after_fudg = market.commodities[CommodityId::Fudg.index()].price;

        assert!(after_gngr < before_gngr * 0.86);
        assert!(after_fudg > before_fudg);
        assert!(matches!(cue, Some(NarrativeCue::MarketCrash { .. })));
    }

    #[test]
    fn simulation_is_deterministic_and_stays_in_price_bounds() {
        let mut a = CandyMarket::new(DEMO_SEED);
        let mut b = CandyMarket::new(DEMO_SEED);
        for _ in 0..500 {
            a.step_tick();
            b.step_tick();
        }
        for i in 0..6 {
            assert!((a.commodities[i].price - b.commodities[i].price).abs() < 1e-5);
            assert!((MIN_PRICE..=MAX_PRICE).contains(&a.commodities[i].price));
            assert!(a.commodities[i].history.len() <= HISTORY_CAP);
        }
    }
}
