//! The snippets of `docs/guide.md`, kept here so that they are always compiled.

use std::cell::{Cell, RefCell};

use serde::{Deserialize, Serialize};
use vsferris::api::client::{ElementBounds, GlKeys, GuiElementSwitch};
use vsferris::api::datastructures::FastSmallDictionary;
use vsferris::api::util::ArrayExtensions;
use vsferris::game_content::{IWorldMapManager, MapAppSide, WorldMapManager};
use vsferris::prelude::*;
use vsferris::{patch, storage};

// Events, commands and timers as plain functions.

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&t!("welcome", player.name()));
}

#[vsferris::command("where", "Says where you stand")]
fn whereabouts(caller: ServerPlayer) -> String {
    match caller.entity() {
        Some(entity) => format!("{:?}", entity.pos().xyz()),
        None => "nowhere".into(),
    }
}

#[vsferris::every(30s)]
fn heartbeat() {
    debug!("still here");
}

// The mod's own system: state that is saved, and what acts on it.

#[derive(Serialize, Deserialize)]
struct Quest {
    title: String,
    target: String,
    count: u32,
}

#[derive(Default, Saved)]
struct Tour {
    broken: Cell<u32>,
}

#[vsferris::class(ModSystem)]
impl Tour {
    #[on(block_broken)]
    fn count(&self, _player: ServerPlayer, _old_block: i32, _selection: BlockSelection) {
        self.broken.set(self.broken.get() + 1);
    }

    #[command("broken", "tour:command-broken")]
    fn report(&self) -> String {
        t!("broken", self.broken.get())
    }

    #[command("announce", "Tells everyone", privilege = "announce")]
    fn announce(&self, times: Option<i32>, rest: String) -> Result<String, String> {
        let Some(api) = server_api() else {
            return Err("no server".into());
        };
        for _ in 0..times.unwrap_or(1).clamp(1, 3) {
            for player in api.world().all_online_players().iter() {
                if let Some(player) = player.cast::<ServerPlayer>() {
                    player.tell(&rest);
                }
            }
        }
        Ok("announced".into())
    }

    fn start(&self, api: Api) {
        if let Some(maps) = api.mod_loader().mod_system_as::<WorldMapManager>() {
            maps.register_map_layer::<Realms>("realms", 0.6);
        }
    }

    fn start_server_side(&self, api: ServerApi) {
        for (file, quest) in storage::load_assets::<Quest>(&api, "config/tour/quests/") {
            info!(
                "{file}: {} ({} x{})",
                quest.title, quest.target, quest.count
            );
        }

        patch::method("Vintagestory.API.Common.EntityAgent", "ReceiveDamage").prefix(|call| {
            let name = call.instance().map(|entity| entity.to_string());
            debug!("damage to {name:?}");
            true
        });
    }

    fn start_client_side(&self, api: ClientApi) {
        let hud = Compass.instantiate(api.clone());
        api.input()
            .register_hot_key("compass", &t!("hotkey-compass"), GlKeys::K);
        api.input().set_hot_key_handler("compass", move |_| {
            if !hud.try_close() {
                hud.try_open();
            }
            true
        });
    }
}

// Messages, and a screen that shows what arrives.

#[vsferris::message]
struct LookAround {}

#[vsferris::message]
struct Warning {
    distance: f64,
}

#[vsferris::on_message]
fn look_around(player: ServerPlayer, _request: LookAround) {
    let Some(entity) = player.entity() else {
        return;
    };
    let here = entity.pos().xyz();
    let nearest = entity
        .world()
        .entities_around(here, 30.0, 10.0)
        .iter()
        .filter(|other| other.matches("game:drifter-*"))
        .map(|bug| bug.pos().xyz().distance_to(here))
        .min_by(f64::total_cmp);
    if let Some(distance) = nearest {
        Warning { distance }.send_to(&player);
    }
}

#[derive(Default)]
struct Journal {
    lines: RefCell<Vec<String>>,
}

#[vsferris::screen(key = J, name = "tour:hotkey-journal")]
impl Journal {
    fn view(&self) -> Panel {
        let mut panel = Panel::new().title(t!("journal-title"));
        let lines = self.lines.borrow();
        if lines.is_empty() {
            panel = panel.text(t!("journal-empty"));
        }
        for line in lines.iter() {
            panel = panel.text(line.clone());
        }
        panel
            .button(t!("journal-ask"), || LookAround {}.send_to_server())
            .button(t!("journal-close"), Self::close)
    }
}

#[vsferris::on_message]
fn warned(warning: Warning) {
    let line = t!("journal-warning", warning.distance.round());
    Journal::update(|journal| journal.lines.borrow_mut().push(line));
}

// Classes of the game's, extended. They register themselves under their names.

/// An item: `"class": "Horn"` in its JSON.
#[derive(Default)]
struct Horn;

#[vsferris::class(Item)]
impl Horn {
    fn on_held_interact_start(
        &self,
        this: &Item,
        _slot: Option<ItemSlot>,
        by_entity: Option<EntityAgent>,
        _block: Option<BlockSelection>,
        _entity: Option<EntitySelection>,
        _first: bool,
        handling: &mut HandHandling,
    ) {
        let Some(blower) = by_entity else { return };
        let world = blower.world();
        let here = blower.pos().xyz();
        world.sound_at("game:sounds/creature/drifter-aggro", here);
        for foe in world.entities_around(here, 30.0, 10.0).iter() {
            if let Some(morale) = foe
                .behavior("Morale")
                .and_then(|behavior| Morale::of(&behavior))
            {
                morale.frighten();
            }
        }
        *handling = HandHandling::PreventDefault;
        debug!("{:?} blew the horn", this.code().map(|c| c.to_string()));
    }
}

/// An entity behavior: `{ "code": "Morale" }` in the entity's `server.behaviors`.
#[derive(Default, Saved)]
struct Morale {
    fear: Cell<f32>,
}

#[vsferris::class(EntityBehavior)]
impl Morale {
    fn on_game_tick(&self, delta_time: f32) {
        self.fear
            .set((self.fear.get() - delta_time / 30.0).max(0.0));
    }

    fn on_entity_receive_damage(&self, _source: Option<DamageSource>, damage: &mut f32) {
        *damage *= 1.0 + self.fear.get();
    }

    #[helper]
    fn frighten(&self) {
        self.fear.set(1.0);
    }
}

/// A block entity: `"entityClass": "Campfire"` in the block's JSON.
#[derive(Default, Saved)]
struct Campfire {
    most_seen: Cell<i32>,
}

#[vsferris::class(BlockEntity)]
impl Campfire {
    #[every(1s)]
    fn watch(&self, this: &BlockEntity) {
        let near = this
            .api()
            .world()
            .entities_around(this.pos().center(), 16.0, 8.0)
            .len();
        if near as i32 > self.most_seen.get() {
            self.most_seen.set(near as i32);
            this.mark_dirty();
        }
    }
}

/// An AI task: `{ "code": "stalk", "priority": 2 }` in the entity's `aitasks`.
#[derive(Default)]
struct Stalk {
    cooldown: Cell<f32>,
}

#[vsferris::class(AiTaskBase, name = "stalk")]
impl Stalk {
    fn should_execute(&self, this: &AiTaskBase) -> bool {
        prey(this).is_some()
    }

    fn start_execute(&self) {
        self.cooldown.set(0.0);
    }

    fn continue_execute(&self, this: &AiTaskBase, delta_time: f32) -> bool {
        let (Some(prey), Some(path)) = (prey(this), this.path_traverser()) else {
            return false;
        };
        self.cooldown.set(self.cooldown.get() - delta_time);
        if self.cooldown.get() <= 0.0 {
            self.cooldown.set(1.0);
            path.navigate_to(prey.pos().xyz(), 0.02, || {}, || {});
        }
        true
    }

    fn finish_execute(&self, this: &AiTaskBase, cancelled: bool) {
        this.base().finish_execute(cancelled);
        if let Some(path) = this.path_traverser() {
            path.stop();
        }
    }
}

fn prey(task: &AiTaskBase) -> Option<Entity> {
    let hunter = task.entity();
    let here = hunter.pos().xyz();
    task.world()
        .entities_around(here, 24.0, 6.0)
        .iter()
        .find(|other| other.matches("game:player"))
}

/// A piece of HUD, which composes a panel itself.
struct Compass;

#[vsferris::class(HudElement)]
impl Compass {
    fn new(_api: ClientApi) -> Self {
        Self
    }

    fn on_gui_opened(&self, this: &HudElement) {
        this.base().on_gui_opened();
        let Some(api) = client_api() else { return };
        if let Some(panel) = Panel::new().text("North").compose(&api, "tour:compass") {
            this.set_single_composer(&panel);
        }
    }
}

/// A layer of the world map.
struct Realms;

#[vsferris::class(MapLayer)]
impl Realms {
    fn new(_api: Api, _map: IWorldMapManager) -> Self {
        Self
    }

    fn title(&self) -> String {
        "Realms".to_owned()
    }

    fn layer_group_code(&self) -> String {
        "realms".to_owned()
    }

    fn data_side(&self) -> MapAppSide {
        MapAppSide::Client
    }
}

/// Heavy work away from the game: the cheapest way across a grid of walking costs.
#[allow(dead_code)]
fn plan_a_route(api: &ServerApi, costs: Vec<Vec<u32>>) {
    fn cheapest(costs: Vec<Vec<u32>>) -> u32 {
        let mut row = vec![u32::MAX; costs.first().map_or(0, Vec::len)];
        for (y, line) in costs.iter().enumerate() {
            let mut left = u32::MAX;
            for (x, cost) in line.iter().enumerate() {
                let from = if x == 0 && y == 0 {
                    0
                } else {
                    row[x].min(left)
                };
                left = from.saturating_add(*cost);
                row[x] = left;
            }
        }
        row.last().copied().unwrap_or_default()
    }

    let world = api.world();
    background(api, costs, cheapest, move |total| {
        info!(
            "the route costs {total}, on day {}",
            world.calendar().total_days()
        );
    });
}

/// Calls that may fail, such as into a mod that may not be there.
#[allow(dead_code)]
fn greet_another_mod(api: &ServerApi) {
    let outcome = try_call(|| {
        api.mod_loader()
            .mod_system("Other.ModSystem")
            .and_then(|system| system.call_dynamic("Greet", &["hello".into()]))
    });
    if let Err(error) = outcome {
        warn!("the other mod refused: {error}");
    }
}

/// A GUI element of the mod's own, with the callback its C# constructor takes.
#[derive(Default)]
struct Toggle;

#[vsferris::class(GuiElementSwitch)]
impl Toggle {}

#[allow(dead_code)]
fn a_toggle(api: ClientApi, bounds: ElementBounds) -> GuiElementSwitch {
    Toggle.instantiate(api, |on| info!("toggled: {on}"), Some(bounds), 30.0, 4.0)
}

/// The standard library works, and generics take their types from Rust.
#[allow(dead_code)]
fn keep_a_ledger(api: &ServerApi) -> std::io::Result<()> {
    let folder = std::path::PathBuf::from(api.get_or_create_data_path("tour"));
    std::fs::write(folder.join("ledger.txt"), "opened\n")?;

    let seen = FastSmallDictionary::<String, i32>::new(4);
    seen.add_with_key_value(&"bug".to_owned(), &3);
    let sorted = ArrayExtensions::contains_as(&[1, 2, 3], &2);
    info!("{:?} bugs, {sorted}", seen.get_at(&"bug".to_owned()));
    Ok(())
}
