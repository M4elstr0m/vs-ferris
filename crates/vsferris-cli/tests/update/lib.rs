//! Built against `otherlib`, then checked against a later one, as a mod is across a game update.

use vsferris::mods::otherlib::{Race, Races};
use vsferris::prelude::*;

#[derive(Default)]
struct Crab;

#[vsferris::class(Race)]
impl Crab {
    fn strength(&self, level: i32) -> i32 {
        level
    }

    fn describe(&self, _this: &Race) -> Option<String> {
        Some("crab".to_owned())
    }
}

#[derive(Default)]
struct Updated;

#[vsferris::class(ModSystem)]
impl Updated {
    fn start_server_side(&self, _api: ServerApi) {
        Races::register(&Crab.instantiate("crab".to_owned()));
        let shouted = Races::shout("claw");
        let described = Races::describe_all();
        info!("{shouted} {described}");
        let mut signs = vec![3];
        Races::negate(&mut signs);
        Races::refuse();
    }
}
