//! Looking at and changing the world, as `api.World` does in the C# API.

use vsferris_abi::{Op, Reader, Writer};

use crate::entity::Entity;
use crate::host;
use crate::math::{BlockPos, Vec3};
use crate::player::Player;

/// The code of the block at a position, or `None` if that chunk is not loaded.
pub fn block_at(position: BlockPos) -> Option<String> {
    host::optional(Op::BlockCode, position.write(Writer::new()), |reader| {
        reader.read_string()
    })
}

/// Places a block without drops or sounds. Use `game:air` to clear. Server side only.
///
/// Returns `false` if no block has that code.
pub fn set_block(position: BlockPos, code: &str) -> bool {
    host::flag(Op::SetBlock, position.write(Writer::new()).str(code))
}

/// Breaks a block as if mined, with drops and sounds. Server side only.
pub fn break_block(position: BlockPos) {
    host::send(Op::BreakBlock, position.write(Writer::new()));
}

/// Spawns a creature or other entity. Server side only.
pub fn spawn_entity(code: &str, position: Vec3) -> Option<Entity> {
    host::optional(
        Op::SpawnEntity,
        position.write(Writer::new().str(code)),
        Entity::read,
    )
}

/// Drops items on the ground. Server side only.
pub fn spawn_item(code: &str, quantity: i32, position: Vec3) -> bool {
    host::flag(
        Op::SpawnItem,
        position.write(Writer::new().str(code).i32(quantity)),
    )
}

/// Every entity within `radius` blocks, players included.
pub fn entities_around(position: Vec3, radius: f32) -> Vec<Entity> {
    host::list(
        Op::EntitiesAround,
        position.write(Writer::new()).f32(radius),
        Entity::read,
    )
}

/// Every player currently connected.
pub fn all_online_players() -> Vec<Player> {
    host::list(Op::OnlinePlayers, Writer::new(), Player::read)
}

/// Plays a sound, such as `game:sounds/effect/anvilhit`, to everyone in earshot.
pub fn play_sound_at(sound: &str, position: Vec3) {
    host::send(Op::PlaySound, position.write(Writer::new().str(sound)));
}

/// The in-game time of day, from 0 to the hours in a day.
pub fn hour_of_day() -> f32 {
    Reader::new(&host::request(Op::HourOfDay, Writer::new())).read_f32()
}

/// Where new players appear.
pub fn default_spawn_position() -> Option<Vec3> {
    host::optional(Op::SpawnPosition, Writer::new(), Vec3::read)
}
