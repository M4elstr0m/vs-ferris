//! Behaviors attach Rust code to blocks, items and entities from their JSON definitions, by the
//! name they were registered under, exactly like behaviors written in C#.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use vsferris_abi::{Reader, Writer};

use crate::entity::Entity;
use crate::math::BlockPos;
use crate::player::{ItemStack, Player};
use crate::runtime::{Shared, add_handler};

/// Whether a behavior took over an interaction or left it to the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Handling {
    /// Let the game and other behaviors carry on.
    #[default]
    PassThrough,
    /// This behavior handled it; skip the default action.
    Handled,
}

/// A player using something on the world.
#[derive(Clone, Debug)]
pub struct Interaction {
    /// Who is interacting.
    pub player: Player,
    /// What they hold.
    pub held: Option<ItemStack>,
    /// The block aimed at, if any.
    pub block: Option<BlockPos>,
    /// The entity aimed at, if any.
    pub entity: Option<Entity>,
}

/// Damage about to be applied to an entity.
#[derive(Clone, Copy, Debug)]
pub struct Damage {
    /// Health points; change it to alter what the entity receives.
    pub amount: f32,
    /// What caused it, if an entity did.
    pub source: Option<Entity>,
}

/// Behavior of items and blocks while held, like `CollectibleBehavior` in C#.
///
/// One value is shared by every collectible listing the behavior.
pub trait CollectibleBehavior: 'static {
    /// Right click.
    fn on_held_interact_start(&mut self, interaction: &Interaction) -> Handling {
        let _ = interaction;
        Handling::PassThrough
    }

    /// Left click.
    fn on_held_attack_start(&mut self, interaction: &Interaction) -> Handling {
        let _ = interaction;
        Handling::PassThrough
    }

    /// A line added to the item's tooltip.
    fn held_item_info(&mut self, stack: &ItemStack) -> Option<String> {
        let _ = stack;
        None
    }
}

/// Behavior of placed blocks, like `BlockBehavior` in C#.
///
/// One value is shared by every block listing the behavior.
pub trait BlockBehavior: 'static {
    /// A player right clicked the block.
    fn on_block_interact_start(&mut self, player: Player, position: BlockPos) -> Handling {
        let _ = (player, position);
        Handling::PassThrough
    }

    /// The block was placed.
    fn on_block_placed(&mut self, position: BlockPos) {
        let _ = position;
    }

    /// The block was removed, whether mined or replaced.
    fn on_block_removed(&mut self, position: BlockPos) {
        let _ = position;
    }
}

/// Behavior of entities, like `EntityBehavior` in C#.
///
/// Each entity gets its own value, created from [`Default`], so fields hold per-entity state.
pub trait EntityBehavior: Default + 'static {
    /// The entity appeared in the world or had this behavior initialised.
    fn on_entity_spawn(&mut self, entity: Entity) {
        let _ = entity;
    }

    /// Runs every game tick, with the seconds since the last one.
    fn on_game_tick(&mut self, entity: Entity, delta_time: f32) {
        let _ = (entity, delta_time);
    }

    /// The entity is about to take damage.
    fn on_entity_receive_damage(&mut self, entity: Entity, damage: &mut Damage) {
        let _ = (entity, damage);
    }

    /// The entity died.
    fn on_entity_death(&mut self, entity: Entity) {
        let _ = entity;
    }

    /// The entity left the world.
    fn on_entity_despawn(&mut self, entity: Entity) {
        let _ = entity;
    }
}

mod hook {
    pub const INTERACT: u8 = 0;
    pub const ATTACK: u8 = 1;
    pub const INFO: u8 = 2;
    pub const BLOCK_INTERACT: u8 = 0;
    pub const BLOCK_PLACED: u8 = 1;
    pub const BLOCK_REMOVED: u8 = 2;
    pub const SPAWN: u8 = 0;
    pub const TICK: u8 = 1;
    pub const DAMAGE: u8 = 2;
    pub const DEATH: u8 = 3;
    pub const DESPAWN: u8 = 4;
}

fn handled(handling: Handling) -> Vec<u8> {
    Writer::new()
        .bool(handling == Handling::Handled)
        .into_bytes()
}

fn optional<T>(reader: &mut Reader<'_>, read: impl FnOnce(&mut Reader<'_>) -> T) -> Option<T> {
    reader.read_bool().then(|| read(reader))
}

fn interaction(reader: &mut Reader<'_>) -> Interaction {
    Interaction {
        player: Player::read(reader),
        held: optional(reader, ItemStack::read),
        block: optional(reader, BlockPos::read),
        entity: optional(reader, Entity::read),
    }
}

pub(crate) fn collectible_handler<B: CollectibleBehavior>(behavior: B) -> u32 {
    let behavior = Shared::new(behavior);
    add_handler(move |reader| {
        let which = reader.read_u8();
        if which == hook::INFO {
            let stack = ItemStack::read(reader);
            return behavior.with(|behavior| {
                let info = behavior.held_item_info(&stack).unwrap_or_default();
                Writer::new().str(&info).into_bytes()
            });
        }
        let interaction = interaction(reader);
        behavior.with(|behavior| {
            handled(match which {
                hook::INTERACT => behavior.on_held_interact_start(&interaction),
                hook::ATTACK => behavior.on_held_attack_start(&interaction),
                _ => Handling::PassThrough,
            })
        })
    })
}

pub(crate) fn block_handler<B: BlockBehavior>(behavior: B) -> u32 {
    let behavior = Shared::new(behavior);
    add_handler(move |reader| {
        let which = reader.read_u8();
        let player = optional(reader, Player::read);
        let position = BlockPos::read(reader);
        behavior.with(|behavior| match (which, player) {
            (hook::BLOCK_INTERACT, Some(player)) => {
                handled(behavior.on_block_interact_start(player, position))
            }
            (hook::BLOCK_PLACED, _) => {
                behavior.on_block_placed(position);
                Vec::new()
            }
            (hook::BLOCK_REMOVED, _) => {
                behavior.on_block_removed(position);
                Vec::new()
            }
            _ => Vec::new(),
        })
    })
}

pub(crate) fn entity_handler<B: EntityBehavior>() -> u32 {
    let instances: Rc<RefCell<HashMap<i64, Rc<Shared<B>>>>> = Rc::default();
    add_handler(move |reader| {
        let which = reader.read_u8();
        let entity = Entity::read(reader);
        let instance = instances
            .borrow_mut()
            .entry(entity.id())
            .or_insert_with(|| Shared::new(B::default()))
            .clone();
        let reply = instance.with(|behavior| match which {
            hook::SPAWN => {
                behavior.on_entity_spawn(entity);
                Vec::new()
            }
            hook::TICK => {
                behavior.on_game_tick(entity, reader.read_f32());
                Vec::new()
            }
            hook::DAMAGE => {
                let mut damage = Damage {
                    amount: reader.read_f32(),
                    source: optional(reader, Entity::read),
                };
                behavior.on_entity_receive_damage(entity, &mut damage);
                Writer::new().f32(damage.amount).into_bytes()
            }
            hook::DEATH => {
                behavior.on_entity_death(entity);
                Vec::new()
            }
            hook::DESPAWN => {
                behavior.on_entity_despawn(entity);
                Vec::new()
            }
            _ => Vec::new(),
        });
        if which == hook::DESPAWN {
            instances.borrow_mut().remove(&entity.id());
        }
        reply
    })
}
