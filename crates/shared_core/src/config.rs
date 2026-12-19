/// Single source of truth for the game's title. Window titles, HUD headers and
/// credits must read from this constant. Official title (finalized 2026-12-19).
pub const PROJECT_NAME: &str = "Galactose Galore";

/// Display name of the companion/sidekick. Read it from here, never hard-code
/// it, so the character can be renamed in one place if needed.
pub const COMPANION_NAME: &str = "Ralsei";

/// Fixed seed for anything random in demo mode (the demo must play the same
/// way every time).
pub const DEMO_SEED: u64 = 0x5EE7_5A11;
