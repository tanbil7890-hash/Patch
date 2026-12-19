//! The bell rescue. Only the host coordinates screens, checkpoints and controls.
//! The underlying flight, trading, combat and dialogue plugins also run standalone.
mod qa;
mod save;
mod ui;
use audio_narrative::{PlaySfx, Sfx, TrackId};
use bevy::{ecs::system::SystemParam, prelude::*};
use gameplay_economy::{
    diabetes::{DiabetesState, GlycemicBand},
    market::CandyMarket,
    rhythm::{
        CandyWeapon, RhythmCombatState, StartEncounterRequest, WeaponFireEvent, WORLD1_ALIENS,
    },
    CampaignActivity, DemoOnlyEconomy, EconomyUpdate,
};
use physics_destruction::destruction::{house_aabbs, GingerbreadHouse, HouseBounds};
use save::{Book, Snapshot};
use shared_core::{BloodSugarLevel, GameMode, NarrativeCue};
use world_3d_art::{CampaignMenu, CampaignView, Finish, Flight, HouseTargets, Page, WorldUpdate};

#[derive(Default, Copy, Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    #[default]
    Off,
    Brief,
    Flight,
    Market,
    Duel,
    Battle,
    Lost,
    Cleared,
    Victory,
}
const ROUTES: [&str; 3] = ["Berry Bend", "Mint Mill", "Honeybell"];
#[derive(Default, Resource)]
pub struct Campaign {
    pub phase: Phase,
    pub chapter: usize,
    pub goal: usize,
    pub points: usize,
    pub rings: usize,
    pub pops: usize,
    pub earned: u32,
    pub score: u64,
    pub route: String,
    pub vs: String,
    pub message: String,
    pub reason: String,
    pub retry_battle: bool,
    pub resumed: bool,
    pub medals: [u8; 3],
    score_before_battle: u64,
    won: u32,
    lost: u32,
    reset_until: f64,
}
impl Campaign {
    fn route(&mut self, i: usize) {
        self.chapter = i;
        self.goal = 2 + i;
        self.route = ROUTES[i].into();
        self.vs = WORLD1_ALIENS[i].name.into();
        self.points = 0;
        self.rings = 0;
        self.pops = 0;
        self.earned = 0;
        self.retry_battle = false;
        self.reason.clear();
        self.message.clear();
    }
    pub fn music(&self) -> Option<TrackId> {
        use Phase::*;
        Some(match self.phase {
            Off => return None,
            Brief | Cleared => TrackId::Lullaby,
            Flight => TrackId::Flight,
            Market | Lost => TrackId::Crash,
            Duel => TrackId::Title,
            Battle => TrackId::Battle,
            Victory => TrackId::End,
        })
    }
    fn deliver(&mut self, finish: Finish) -> Result<u32, String> {
        match finish {
            Finish::Boundary => {
                return Err(
                    "Out of the valley. Follow the peppermint rings back to the river.".into(),
                )
            }
            Finish::Ground => {
                return Err(
                    "The wings caught the ground. Hold W to climb and level out after a turn."
                        .into(),
                )
            }
            Finish::Delivered if self.points < self.goal => {
                return Err(format!(
                    "{} of {} points. Pass through a ring or pop a Glaze saucer for one point.",
                    self.points, self.goal
                ))
            }
            Finish::Delivered => {}
        }
        self.earned = 60 + 20 * self.rings as u32 + 35 * self.pops as u32;
        self.score += self.rings as u64 * 100 + self.pops as u64 * 180;
        Ok(self.earned)
    }
}
pub struct CampaignPlugin;
impl Plugin for CampaignPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CampaignMenu>()
            .init_resource::<Campaign>()
            .init_resource::<Book>()
            .add_systems(Startup, save::load)
            .add_systems(Update, (targets, choose).before(WorldUpdate))
            .add_systems(Update, configure.after(WorldUpdate).before(EconomyUpdate))
            .add_systems(Update, settle.after(EconomyUpdate))
            .add_systems(PostUpdate, feedback);
        ui::install(app);
        crate::proof::install(app, false);
        if app.world().get_resource::<GameMode>() != Some(&GameMode::Demo) {
            qa::install(app);
            crate::air_check::install(app);
            crate::bomber_check::install(app);
            crate::story_check::install(app);
        } else {
            crate::takeover::install(app);
        }
    }
}
fn targets(q: Query<(&Transform, &HouseBounds, &GingerbreadHouse)>, mut out: ResMut<HouseTargets>) {
    out.0 = house_aabbs(q.iter());
}

#[derive(SystemParam)]
struct Journey<'w> {
    c: ResMut<'w, Campaign>,
    menu: ResMut<'w, CampaignMenu>,
    book: ResMut<'w, Book>,
    flight: ResMut<'w, Flight>,
    combat: ResMut<'w, RhythmCombatState>,
    market: ResMut<'w, CandyMarket>,
    sugar: ResMut<'w, BloodSugarLevel>,
    health: ResMut<'w, DiabetesState>,
    sound: MessageWriter<'w, PlaySfx>,
}
impl Journey<'_> {
    fn checkpoint(&mut self, next: Phase) {
        let mut state = Snapshot::capture(self);
        state.next = next;
        if self.c.phase == Phase::Cleared && next == Phase::Brief {
            state.chapter += 1;
        }
        self.menu.saved = next != Phase::Victory;
        self.c.message = if self.book.commit(state) {
            String::new()
        } else {
            "Checkpoint held for this session".into()
        };
    }
    fn reset(&mut self) {
        *self.c = default();
        self.c.route(0);
        self.c.phase = Phase::Brief;
        *self.combat = default();
        *self.market = default();
        self.health.reset(&mut self.sugar);
        self.checkpoint(Phase::Brief);
    }
    fn enter(&mut self) {
        if let Some(data) = self.book.saved.clone().filter(|s| s.next != Phase::Victory) {
            data.restore(self);
            self.c.resumed = true;
        } else {
            self.reset();
        }
        self.flight.hidden = false;
        self.flight.page = Page::Story;
        self.sound.write(PlaySfx(Sfx::Shimmer));
    }
    fn home(&mut self) {
        if self.c.phase == Phase::Market && !self.health.is_game_over() {
            self.checkpoint(Phase::Market);
        }
        self.c.phase = Phase::Off;
        self.flight.page = Page::Title;
        self.flight.hidden = false;
        self.combat.clear();
        self.market.terminal_open = false;
    }
    fn lose(&mut self, why: String) {
        self.c.retry_battle = matches!(self.c.phase, Phase::Battle | Phase::Market);
        self.c.phase = Phase::Lost;
        self.c.reason = why;
        self.c.message.clear();
        self.combat.clear();
        self.flight.page = Page::Story;
        self.sound.write(PlaySfx(Sfx::Miss));
    }
    fn fly(&mut self) {
        self.c.phase = Phase::Flight;
        self.c.points = 0;
        self.c.message.clear();
        self.flight.launch();
    }
}
fn choose(
    mut j: Journey,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mode: Res<GameMode>,
    time: Res<Time>,
    mut view: ResMut<CampaignView>,
    mut starts: MessageWriter<StartEncounterRequest>,
) {
    use Phase::*;
    let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
    let click = std::mem::take(&mut j.menu.start);
    let now = time.elapsed_secs_f64();
    if *mode == GameMode::Demo {
        if j.c.phase != Off {
            j.c.phase = Off;
        }
        *view = default();
        return;
    }
    if j.c.phase == Off {
        if j.flight.page == Page::Title && !j.flight.was_demo {
            // Enter belongs to Story mode (the main mode); C starts the campaign.
            if keys.just_pressed(KeyCode::KeyC) || click {
                // A checkpoint can reopen the market this frame, where C buys a snack.
                keys.reset(KeyCode::KeyC);
                j.enter();
            } else if keys.just_pressed(KeyCode::KeyF) {
                keys.reset(KeyCode::KeyF);
                j.flight.launch();
            }
        }
    } else if j.c.phase != Flight && keys.just_pressed(KeyCode::Escape) {
        j.home();
    } else if keys.just_pressed(KeyCode::Backspace) && matches!(j.c.phase, Brief | Duel | Market) {
        if j.c.reset_until > now {
            j.reset();
        } else {
            j.c.reset_until = now + 3.;
            j.c.message = "Press Backspace again to restart the campaign".into();
        }
    } else if enter {
        match j.c.phase {
            Brief => j.fly(),
            Market => {
                j.c.phase = Duel;
                j.checkpoint(Duel);
            }
            Duel => {
                j.c.phase = Battle;
                j.c.won = j.combat.encounters_won;
                j.c.lost = j.combat.encounters_lost;
                j.c.score_before_battle = j.c.score;
                starts.write(StartEncounterRequest {
                    alien_index: j.c.chapter,
                    demo_auto_play: false,
                });
            }
            Lost => {
                let again = j.c.retry_battle;
                if let Some(s) = j.book.saved.clone() {
                    // Timing belongs to the player, even when the attempt failed.
                    let offset = j.combat.judge_offset_secs;
                    s.restore(&mut j);
                    j.combat.judge_offset_secs = offset;
                } else {
                    j.reset();
                }
                if !again {
                    j.fly();
                }
            }
            Cleared => {
                let i = j.c.chapter + 1;
                j.c.route(i);
                j.c.phase = Brief;
            }
            Victory => {
                keys.clear_just_pressed(KeyCode::Enter);
                j.home();
            }
            _ => {}
        }
    }
    if j.c.reset_until > 0. && now >= j.c.reset_until {
        j.c.message.clear();
        j.c.reset_until = 0.;
    }
    let c = &j.c;
    *view = CampaignView {
        active: c.phase != Off,
        chapter: c.chapter,
        lock_controls: !matches!(c.phase, Off | Flight),
        battle: matches!(c.phase, Duel | Battle),
        market: c.phase == Market,
        finale: matches!(c.phase, Cleared | Victory),
        cleared: c.medals.iter().filter(|&&m| m > 0).count(),
    };
}

fn configure(c: Res<Campaign>, f: Res<Flight>, mut h: ResMut<DemoOnlyEconomy>) {
    h.hidden = f.hidden && c.phase != Phase::Market;
    h.campaign = match c.phase {
        Phase::Flight if f.page == Page::Flying => CampaignActivity::Flight,
        Phase::Market => CampaignActivity::Market,
        Phase::Battle => CampaignActivity::Battle,
        _ => CampaignActivity::Off,
    };
}

fn settle(mut j: Journey, mode: Res<GameMode>) {
    use Phase::*;
    if *mode != GameMode::Full || j.c.phase == Off {
        return;
    }
    if j.health.is_game_over() && matches!(j.c.phase, Flight | Market | Battle) {
        j.lose("Sugar overload. Try a lighter load or use a tea at the market.".into());
        return;
    }
    match j.c.phase {
        Flight => {
            if j.flight.page == Page::Title {
                j.home();
                return;
            }
            j.c.rings = j.flight.hit;
            j.c.pops = j.flight.pops();
            j.c.points = j.c.rings + j.c.pops;
            if j.flight.page != Page::Results {
                return;
            }
            let finish = j.flight.finish;
            match j.c.deliver(finish) {
                Err(reason) => j.lose(reason),
                Ok(cash) => {
                    j.market.cash += cash as f32;
                    j.market.status_note = format!("Delivery paid out +${cash}");
                    j.c.phase = Market;
                    j.flight.page = Page::Story;
                    j.checkpoint(Market);
                    j.sound.write(PlaySfx(Sfx::Shimmer));
                }
            }
        }
        Battle => {
            if let Some(enc) = j.combat.active.as_ref() {
                j.c.score = j.c.score_before_battle + enc.score;
            }
            if j.combat.encounters_lost > j.c.lost {
                j.lose(
                    "Shield down. Tap D F J K as notes meet the line, or press H for assistance."
                        .into(),
                );
            } else if j.combat.encounters_won > j.c.won {
                let i = j.c.chapter;
                j.c.medals[i] = if j.c.points >= 9 {
                    3
                } else if j.c.points >= j.c.goal + 2 {
                    2
                } else {
                    1
                };
                j.c.score += 500 * (i + 1) as u64;
                j.health.bitter_tea_doses += 1;
                j.sugar.0 = (j.sugar.0 - 0.18).max(0.08);
                j.c.phase = if i == ROUTES.len() - 1 {
                    Victory
                } else {
                    Cleared
                };
                let next = if j.c.phase == Victory { Victory } else { Brief };
                j.checkpoint(next);
                j.sound.write(PlaySfx(Sfx::Shimmer));
            }
        }
        _ => {}
    }
}

fn feedback(
    mut cues: MessageReader<NarrativeCue>,
    mut fire: MessageReader<WeaponFireEvent>,
    c: Res<Campaign>,
    mut sounds: MessageWriter<PlaySfx>,
) {
    if c.phase == Phase::Off {
        cues.clear();
        fire.clear();
        return;
    }
    for cue in cues.read() {
        let fx = match cue {
            NarrativeCue::RhythmMiss => Sfx::Miss,
            NarrativeCue::SugarWarning | NarrativeCue::SugarCritical => Sfx::SugarWarning,
            NarrativeCue::GingerbreadCollapsed => Sfx::GingerbreadCrunch,
            _ => continue,
        };
        sounds.write(PlaySfx(fx));
    }
    for shot in fire.read() {
        sounds.write(PlaySfx(if shot.railgun_overcharge {
            Sfx::SlimeSplat
        } else {
            Sfx::HitPerfect
        }));
    }
}
