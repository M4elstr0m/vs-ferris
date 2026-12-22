use serde::Serialize;
use serde::de::DeserializeOwned;
use vsferris_abi::{Op, Reader, Writer};

use crate::host;
use crate::math::Vec3;

/// A handle to an entity in the world.
///
/// The handle stays valid to hold after the entity is gone: queries then return `None` and
/// actions do nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entity {
    id: i64,
}

impl Entity {
    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        Self {
            id: reader.read_i64(),
        }
    }

    fn arguments(self) -> Writer {
        Writer::new().i64(self.id)
    }

    /// The game's numeric id for this entity.
    pub fn id(self) -> i64 {
        self.id
    }

    /// The asset code, such as `game:drifter-normal`.
    pub fn code(self) -> Option<String> {
        host::optional(Op::EntityCode, self.arguments(), |reader| {
            reader.read_string()
        })
    }

    /// Where the entity is.
    pub fn position(self) -> Option<Vec3> {
        host::optional(Op::EntityPosition, self.arguments(), Vec3::read)
    }

    /// Whether the entity exists and is alive.
    pub fn is_alive(self) -> bool {
        host::flag(Op::EntityAlive, self.arguments())
    }

    /// Current health, for entities that have any.
    pub fn health(self) -> Option<f32> {
        host::optional(
            Op::EntityHealth,
            self.arguments(),
            |reader: &mut Reader<'_>| reader.read_f32(),
        )
    }

    /// Sets current health. Server side only.
    pub fn set_health(self, health: f32) {
        host::send(Op::EntitySetHealth, self.arguments().f32(health));
    }

    /// Deals damage, subject to armour and behaviors. Server side only.
    pub fn damage(self, amount: f32) {
        host::send(Op::EntityDamage, self.arguments().f32(amount));
    }

    /// Kills the entity. Server side only.
    pub fn die(self) {
        host::send(Op::EntityDie, self.arguments());
    }

    /// Moves the entity. Server side only.
    pub fn teleport_to(self, position: Vec3) {
        host::send(Op::EntityTeleport, position.write(self.arguments()));
    }

    /// Reads a value stored with [`Entity::set_attribute`].
    pub fn attribute<T: DeserializeOwned>(self, key: &str) -> Option<T> {
        let json = host::optional(Op::EntityAttribute, self.arguments().str(key), |reader| {
            reader.read_string()
        })?;
        serde_json::from_str(&json).ok()
    }

    /// Stores a value in the entity's watched attributes, which the game saves with the entity
    /// and syncs from server to clients.
    pub fn set_attribute<T: Serialize>(self, key: &str, value: &T) {
        match serde_json::to_string(value) {
            Ok(json) => host::send(Op::EntitySetAttribute, self.arguments().str(key).str(&json)),
            Err(error) => log::error!("cannot store attribute {key}: {error}"),
        }
    }
}
