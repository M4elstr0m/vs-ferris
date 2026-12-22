//! A server-side test mod: it calls the API against a real world and logs `SMOKE ok:` or
//! `SMOKE FAIL:` for every expectation. Run it with `just smoke`.

use serde::{Deserialize, Serialize};
use vsferris::prelude::*;

const DRIFTER: &str = "game:drifter-normal";
const ROCK: &str = "game:rock-granite";
const BEACON: &str = "smoke:beacon";
const NUMBERS: Channel<u32> = Channel::new("smoke:numbers");

fn check(name: &str, passed: bool) {
    if passed {
        info!("SMOKE ok: {name}");
    } else {
        error!("SMOKE FAIL: {name}");
    }
}

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
struct Record {
    name: String,
    values: Vec<f32>,
}

#[derive(Default)]
struct Smoke {
    ticks: u32,
    ticks_when_unregistered: u32,
    listener: Option<vsferris::ListenerId>,
    spawned: Vec<Entity>,
    drifter: Option<Entity>,
}

impl ModSystem for Smoke {
    fn start(&mut self, api: &mut Api<Self>) {
        api.register_collectible_behavior("SmokeInfo", Info);
        api.register_block_behavior("SmokeBeacon", Beacon);
        api.register_entity_behavior::<Tracker>("SmokeTracker");
        api.network().register_channel(NUMBERS);
    }

    fn start_server_side(&mut self, api: &mut ServerApi<Self>) {
        api.event().on_entity_spawn(Self::saw_spawn);
        self.listener = Some(
            api.event()
                .register_game_tick_listener(Duration::from_millis(100), Self::tick),
        );
        api.event()
            .register_callback(Duration::from_secs(3), Self::run_checks);

        let record = Record {
            name: "épée".to_owned(),
            values: vec![1.5, -2.0],
        };
        api.store_data("record", &record);
        check("save data", api.get_data("record") == Some(record.clone()));
        api.store_mod_config(&record, "vsferris-smoke.json");
        check(
            "mod config",
            api.load_mod_config("vsferris-smoke.json") == Some(record),
        );
        check(
            "missing config is none",
            api.load_mod_config::<Record>("vsferris-absent.json")
                .is_none(),
        );

        api.chat_command("smokepanic")
            .requires_privilege(privilege::CONTROL_SERVER)
            .handle_with(|_, _| panic!("deliberate panic from the smoke mod"));
        api.chat_command("smokecheck")
            .with_description("Reports whether the mod survived")
            .requires_privilege(privilege::CONTROL_SERVER)
            .handle_with(|smoke, call| {
                TextCommandResult::success(format!(
                    "SMOKE ok: command after panic, {} ticks, args {:?}",
                    smoke.ticks, call.args
                ))
            });
    }
}

impl Smoke {
    fn tick(&mut self, delta_time: f32) {
        if self.ticks == 0 {
            check("tick listener", delta_time > 0.0);
        }
        self.ticks += 1;
    }

    fn saw_spawn(&mut self, entity: Entity) {
        self.spawned.push(entity);
    }

    fn run_checks(&mut self) {
        let Some(spawn) = world::default_spawn_position() else {
            return check("spawn position", false);
        };
        let above = spawn.block_pos().up(3);

        check("set block", world::set_block(above, ROCK));
        check(
            "read block",
            world::block_at(above).as_deref() == Some(ROCK),
        );
        check("unknown block", !world::set_block(above, "game:nonsense"));
        check("place behavior block", world::set_block(above, BEACON));
        check("remove behavior block", world::set_block(above, "game:air"));

        let Some(drifter) = world::spawn_entity(DRIFTER, spawn) else {
            return check("spawn entity", false);
        };
        self.drifter = Some(drifter);
        check("entity code", drifter.code().as_deref() == Some(DRIFTER));
        check(
            "entity position",
            drifter
                .position()
                .is_some_and(|p| p.distance_to(spawn) < 2.0),
        );
        check("entity alive", drifter.is_alive());
        check("entity health", drifter.health().is_some_and(|h| h > 0.0));
        drifter.set_health(8.0);
        check("set health", drifter.health() == Some(8.0));
        drifter.damage(4.0);
        check(
            "damage altered by entity behavior",
            drifter.health() == Some(6.0),
        );
        drifter.set_attribute("mood", &42_u32);
        check(
            "entity attribute",
            drifter.attribute("mood") == Some(42_u32),
        );
        check(
            "entities around",
            world::entities_around(spawn, 5.0).contains(&drifter),
        );
        check("spawn item", world::spawn_item("game:stick", 3, spawn));
        check("hour of day", (0.0..48.0).contains(&world::hour_of_day()));
        world::play_sound_at("game:sounds/effect/anvilhit", spawn);
        check("no players online", world::all_online_players().is_empty());
        NUMBERS.broadcast(&7);

        Self::server_api()
            .event()
            .register_callback(Duration::from_secs(2), Self::check_events);
    }

    fn check_events(&mut self) {
        let drifter = self.drifter;
        check(
            "spawn event",
            drifter.is_some_and(|d| self.spawned.contains(&d)),
        );
        if let Some(drifter) = drifter {
            drifter.die();
            check("entity dies", !drifter.is_alive());
        }
        check("ticks keep coming", self.ticks > 10);

        let mut api = Self::server_api();
        if let Some(listener) = self.listener.take() {
            api.event().unregister(listener);
        }
        self.ticks_when_unregistered = self.ticks;
        api.event()
            .register_callback(Duration::from_secs(1), Self::finish);
    }

    fn finish(&mut self) {
        check(
            "unregistered listener stops",
            self.ticks == self.ticks_when_unregistered,
        );
        info!("SMOKE done");
    }
}

struct Info;

impl CollectibleBehavior for Info {}

struct Beacon;

impl BlockBehavior for Beacon {
    fn on_block_placed(&mut self, _position: BlockPos) {
        check("block behavior placed", true);
    }

    fn on_block_removed(&mut self, _position: BlockPos) {
        check("block behavior removed", true);
    }
}

#[derive(Default)]
struct Tracker {
    ticked: bool,
}

impl EntityBehavior for Tracker {
    fn on_entity_spawn(&mut self, _entity: Entity) {
        check("entity behavior spawn", true);
    }

    fn on_game_tick(&mut self, _entity: Entity, _delta_time: f32) {
        if !self.ticked {
            self.ticked = true;
            check("entity behavior tick", true);
        }
    }

    fn on_entity_receive_damage(&mut self, _entity: Entity, damage: &mut Damage) {
        damage.amount /= 2.0;
    }

    fn on_entity_death(&mut self, _entity: Entity) {
        check("entity behavior death", true);
    }
}

vsferris::mod_system!(Smoke);
