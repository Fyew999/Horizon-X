//! The official game executable (docs/layers.md, "How a Horizon crate plugs in").
#![forbid(unsafe_code)]

/// The game identity marker for launcher imports, retained by `main`.
static GAME_IDENTITY: [u8; horizon_game::GAME_IDENTITY.len()] = horizon_game::GAME_IDENTITY;

fn main() {
    // The official game executable loads installed native mods itself, so a mod does not need
    // the launcher to be open or a launcher-built copy of this executable. Register Horizon's
    // own parts first, then let the mod host load checked libraries from the executable folder
    // and start the engine.
    horizon_mod_host::main_with_registered(|| {
        std::hint::black_box(&GAME_IDENTITY);
        horizon_official::register();
    });
}
