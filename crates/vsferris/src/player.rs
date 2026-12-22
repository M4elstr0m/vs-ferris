use vsferris_abi::{Op, Reader, Writer};

use crate::entity::Entity;
use crate::host;
use crate::math::Vec3;

/// A stack of items or blocks, copied out of an inventory at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemStack {
    /// The asset code, such as `game:torch-basic-lit-up`.
    pub code: String,
    /// How many are in the stack.
    pub quantity: i32,
}

impl ItemStack {
    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        Self {
            code: reader.read_string(),
            quantity: reader.read_i32(),
        }
    }
}

/// A handle to a player. It is valid for as long as the game runs; store [`Player::uid`] to
/// recognise a player across sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Player {
    handle: u32,
}

impl Player {
    pub(crate) fn read(reader: &mut Reader<'_>) -> Self {
        Self {
            handle: reader.read_u32(),
        }
    }

    pub(crate) fn write(self, writer: Writer) -> Writer {
        writer.u32(self.handle)
    }

    fn arguments(self) -> Writer {
        self.write(Writer::new())
    }

    /// The player's permanent unique id.
    pub fn uid(self) -> String {
        self.names().0
    }

    /// The player's display name.
    pub fn name(self) -> String {
        self.names().1
    }

    fn names(self) -> (String, String) {
        host::optional(Op::PlayerName, self.arguments(), |reader| {
            (reader.read_string(), reader.read_string())
        })
        .unwrap_or_default()
    }

    /// The player's body in the world.
    pub fn entity(self) -> Option<Entity> {
        host::optional(Op::PlayerEntity, self.arguments(), Entity::read)
    }

    /// Where the player is.
    pub fn position(self) -> Option<Vec3> {
        self.entity()?.position()
    }

    /// Shows a line in the player's chat.
    pub fn send_message(self, message: &str) {
        host::send(Op::PlayerSendMessage, self.arguments().str(message));
    }

    /// What the player holds in the active hotbar slot.
    pub fn held_item(self) -> Option<ItemStack> {
        host::optional(Op::PlayerHeldItem, self.arguments(), ItemStack::read)
    }

    /// Turns the held stack into another collectible, keeping its quantity and attributes.
    /// This is how variants are switched, such as a lantern being lit. Server side only.
    pub fn replace_held_item(self, code: &str) -> bool {
        host::flag(Op::PlayerReplaceHeldItem, self.arguments().str(code))
    }

    /// Gives items, dropping what does not fit at the player's feet. Server side only.
    pub fn give_item(self, code: &str, quantity: i32) -> bool {
        host::flag(Op::PlayerGiveItem, self.arguments().str(code).i32(quantity))
    }

    /// Whether the player holds a privilege; see [`crate::privilege`].
    pub fn has_privilege(self, privilege: &str) -> bool {
        host::flag(Op::PlayerHasPrivilege, self.arguments().str(privilege))
    }
}
