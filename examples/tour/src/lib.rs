//! The snippets of `docs/guide.md`, kept here so that they are always compiled.
//! `just lint` checks them; nothing here is run.

use std::cell::Cell;

use serde::{Deserialize, Serialize};
use vsferris::api::client::{ElementBounds, ElementStdBounds, GlKeys, GuiElementSwitch};
use vsferris::api::datastructures::FastSmallDictionary;
use vsferris::api::util::ArrayExtensions;
use vsferris::game_content::{EnumMapAppSide, IWorldMapManager, WorldMapManager};
use vsferris::prelude::*;
use vsferris::{patch, storage};

const WARNINGS: Channel<Warning> = Channel::new("tour:warnings");

#[derive(Serialize, Deserialize)]
struct Warning {
    distance: f64,
}

#[derive(Serialize, Deserialize)]
struct Quest {
    title: String,
    target: String,
    count: u32,
}

#[derive(Default)]
struct Tour {
    broken: Cell<u32>,
}

#[vsferris::class(ModSystem)]
impl Tour {
    fn start(&self, api: ICoreAPI) {
        api.register_item_class("Horn", &class_of::<Horn>());
        api.register_entity_behavior_class("Morale", &class_of::<Morale>());
        api.register_block_entity_class("Watchfire", &class_of::<Watchfire>());
        AiTaskRegistry::register::<Stalk>("stalk");
        if let Some(maps) = api.mod_loader().get_mod_system_as::<WorldMapManager>() {
            maps.register_map_layer::<Realms>("realms", 0.6);
        }
        WARNINGS.register(&api);
    }

    fn start_server_side(&self, api: ICoreServerAPI) {
        api.event().on_did_break_block(on(Self::count));
        api.chat_commands()
            .create_with_name("broken")
            .with_description("How many blocks were broken")
            .requires_privilege("chat")
            .handle_with(on(Self::report));

        for (file, quest) in storage::load_assets::<Quest>(&api, "config/tour/quests/") {
            info!(
                "{file}: {} ({} x{})",
                quest.title, quest.target, quest.count
            );
        }
        self.broken.set(storage::load("broken").unwrap_or_default());
        api.event().on_game_world_save(on(Self::keep));

        patch::method("Vintagestory.API.Common.EntityAgent", "ReceiveDamage").prefix(|call| {
            let name = call.instance().map(|entity| entity.to_string());
            debug!("damage to {name:?}");
            true
        });
    }

    fn start_client_side(&self, api: ICoreClientAPI) {
        WARNINGS.on_server_message(&api, |warning| {
            if let Some(api) = client_api() {
                api.show_chat_message(&format!("Orcs at {:.0} blocks", warning.distance));
            }
        });

        let hud = Compass.instantiate(api.clone());
        api.input()
            .register_hot_key("compass", "Show the compass", GlKeys::K);
        api.input().set_hot_key_handler("compass", move |_| {
            if !hud.try_close() {
                hud.try_open();
            }
            true
        });
    }
}

impl Tour {
    fn count(&self, _player: IServerPlayer, _old_block: i32, _selection: BlockSelection) {
        self.broken.set(self.broken.get() + 1);
    }

    fn report(&self, _call: TextCommandCallingArgs) -> TextCommandResult {
        TextCommandResult::success_with(&format!("{} blocks", self.broken.get()), null)
    }

    fn keep(&self) {
        storage::save("broken", &self.broken.get());
    }
}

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
        handling: &mut EnumHandHandling,
    ) {
        let Some(blower) = by_entity else { return };
        let world = blower.world();
        let here = blower.pos().xyz();
        world.play_sound_at_with_location_posx_posy(
            "game:sounds/creature/drifter-aggro",
            here.x,
            here.y,
            here.z,
        );
        for foe in world.get_entities_around(here, 30.0, 10.0).iter() {
            if let Some(morale) = foe
                .get_behavior("Morale")
                .and_then(|behavior| behavior.rust_state::<Morale>())
            {
                morale.frighten();
            }
        }
        *handling = EnumHandHandling::PreventDefault;
        debug!("{:?} blew the horn", this.code().map(|c| c.to_string()));
    }
}

/// An entity behavior: `{ "code": "Morale" }` in the entity's `server.behaviors`.
#[derive(Default)]
struct Morale {
    fear: Cell<f32>,
}

impl Morale {
    fn frighten(&self) {
        self.fear.set(1.0);
    }
}

#[vsferris::class(EntityBehavior)]
impl Morale {
    fn property_name(&self) -> String {
        "Morale".to_owned()
    }

    fn on_game_tick(&self, delta_time: f32) {
        self.fear
            .set((self.fear.get() - delta_time / 30.0).max(0.0));
    }

    fn on_entity_receive_damage(&self, _source: Option<DamageSource>, damage: &mut f32) {
        *damage *= 1.0 + self.fear.get();
    }
}

/// A block entity: `"entityClass": "Watchfire"` in the block's JSON.
#[derive(Default)]
struct Watchfire {
    seen: Cell<i32>,
}

#[vsferris::class(BlockEntity)]
impl Watchfire {
    fn initialize(&self, this: &BlockEntity, api: ICoreAPI) {
        this.base().initialize(api.clone());
        if api.side() == EnumAppSide::Server {
            let fire = this.clone();
            this.register_game_tick_listener(
                move |_| {
                    let near =
                        fire.api()
                            .world()
                            .get_entities_around(fire.pos().center(), 16.0, 8.0);
                    debug!("{} creatures near the fire", near.len());
                },
                1000,
            );
        }
    }

    fn to_tree_attributes(&self, this: &BlockEntity, tree: Option<ITreeAttribute>) {
        this.base().to_tree_attributes(tree.clone());
        if let Some(tree) = tree {
            tree.set_int("seen", self.seen.get());
        }
    }

    fn from_tree_attributes(
        &self,
        this: &BlockEntity,
        tree: Option<ITreeAttribute>,
        world: IWorldAccessor,
    ) {
        this.base().from_tree_attributes(tree.clone(), world);
        if let Some(tree) = tree {
            self.seen.set(tree.get_int("seen"));
        }
    }
}

/// An AI task: `{ "code": "stalk", "priority": 2 }` in the entity's `aitasks`.
#[derive(Default)]
struct Stalk {
    cooldown: Cell<f32>,
}

#[vsferris::class(AiTaskBase)]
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
    let hunter = task.entity()?;
    let here = hunter.pos().xyz();
    task.world()
        .get_entities_around(here, 24.0, 6.0)
        .iter()
        .find(|other| other.code().is_some_and(|code| code == "game:player"))
}

/// A piece of HUD.
struct Compass;

#[vsferris::class(HudElement)]
impl Compass {
    fn new(_api: ICoreClientAPI) -> Self {
        Self
    }

    fn on_gui_opened(&self, this: &HudElement) {
        this.base().on_gui_opened();
        let Some(api) = client_api() else { return };
        let (Some(dialog), Some(background)) = (
            ElementStdBounds::autosized_main_dialog(),
            ElementStdBounds::dialog_background(),
        ) else {
            return;
        };
        let line = ElementBounds::fixed(0, 30);
        line.set_fixed_width(200.0);
        line.set_fixed_height(30.0);
        background.with_child(&line);
        let composer = api
            .gui()
            .create_compo("tour:compass", &dialog)
            .add_shaded_dialog_bg(&background)
            .add_static_text("North", &CairoFont::white_small_text(), &line)
            .compose();
        this.set_single_composer(&composer);
    }
}

/// A layer of the world map.
struct Realms;

#[vsferris::class(MapLayer)]
impl Realms {
    fn new(_api: ICoreAPI, _map: IWorldMapManager) -> Self {
        Self
    }

    fn title(&self) -> String {
        "Realms".to_owned()
    }

    fn layer_group_code(&self) -> String {
        "realms".to_owned()
    }

    fn data_side(&self) -> EnumMapAppSide {
        EnumMapAppSide::Client
    }
}

/// Heavy work away from the game: the cheapest way across a grid of walking costs.
#[allow(dead_code)]
fn plan_a_route(api: &ICoreServerAPI, costs: Vec<Vec<u32>>) {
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
fn greet_another_mod(api: &ICoreServerAPI) {
    let outcome = try_call(|| {
        api.mod_loader()
            .get_mod_system("Other.ModSystem")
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
fn a_toggle(api: ICoreClientAPI, bounds: ElementBounds) -> GuiElementSwitch {
    Toggle.instantiate(api, |on| info!("toggled: {on}"), Some(bounds), 30.0, 4.0)
}

/// The standard library works, and generics take their types from Rust.
#[allow(dead_code)]
fn keep_a_ledger(api: &ICoreServerAPI) -> std::io::Result<()> {
    let folder = std::path::PathBuf::from(api.get_or_create_data_path("tour"));
    std::fs::write(folder.join("ledger.txt"), "opened\n")?;

    let seen = FastSmallDictionary::<String, i32>::new(4);
    seen.add_with_key_value(&"orc".to_owned(), &3);
    let sorted = ArrayExtensions::contains_as(&[1, 2, 3], &2);
    info!("{:?} orcs, {sorted}", seen.get_at(&"orc".to_owned()));
    Ok(())
}
