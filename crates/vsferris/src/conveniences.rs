// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What C# gets from implicit conversions and operators.

use std::rc::Rc;

use crate::api::client::ClientApi;
use crate::api::common::entities::Entity;
use crate::api::common::{
    Api, AssetLocation, ChatType, EntityPlayer, ItemStack, Player, TextCommandResult, World,
};
use crate::api::config::GlobalConstants;
use crate::api::server::{ServerApi, ServerPlayer};
use crate::math::{BlockPos, Vec3d};
use crate::rt::{RustClass, class_of, null};

/// As in C#, a string without a domain is one of the game's own.
impl PartialEq<str> for AssetLocation {
    fn eq(&self, other: &str) -> bool {
        let code = self.to_string();
        match other.split_once(':') {
            Some(_) => code == other,
            None => code.strip_prefix("game:") == Some(other),
        }
    }
}

impl PartialEq<&str> for AssetLocation {
    fn eq(&self, other: &&str) -> bool {
        *self == **other
    }
}

/// A command handler's success, with what it says: `"done".into()`.
impl From<&str> for TextCommandResult {
    fn from(message: &str) -> Self {
        TextCommandResult::success_with(message, null)
    }
}

impl From<String> for TextCommandResult {
    fn from(message: String) -> Self {
        message.as_str().into()
    }
}

impl ItemStack {
    /// `domain:path` of the item or block stacked, such as `"game:stick"`.
    pub fn code(&self) -> String {
        self.collectible()
            .and_then(|collectible| collectible.code())
            .map(|code| code.to_string())
            .unwrap_or_default()
    }
}

impl World {
    /// A stack of the item or block with this code, if there is one.
    pub fn item_stack(&self, code: &str, size: i32) -> Option<ItemStack> {
        match self.item(code) {
            Some(item) => Some(ItemStack::new_with_item_and_stacksize(&item, size)),
            None => self
                .block(code)
                .map(|block| ItemStack::new_with_block_and_stacksize(&block, size)),
        }
    }

    /// Drops a stack on the ground.
    pub fn drop_stack(&self, stack: &ItemStack, at: Vec3d) {
        self.spawn_item_entity_by_position(stack, at);
    }

    /// Puts a new creature of this type, such as `"game:drifter-normal"`, into the world.
    pub fn spawn_creature(&self, code: &str, at: Vec3d) -> Option<Entity> {
        let kind = self.entity_type(code)?;
        let creature = self.class_registry().create_entity(&kind);
        creature.pos().set_pos_vec3d(at);
        self.spawn_entity(&creature);
        Some(creature)
    }

    /// Plays a sound, such as `"game:sounds/creature/drifter-aggro"`, to all who are near.
    pub fn sound_at(&self, sound: &str, at: Vec3d) {
        self.play_sound_at_with_location_xyz(sound, at.x, at.y, at.z);
    }
}

impl Player {
    /// The name the player goes by.
    pub fn name(&self) -> String {
        self.player_name()
    }

    /// What the player holds in the selected hotbar slot.
    pub fn held_stack(&self) -> Option<ItemStack> {
        self.inventory_manager().active_hotbar_slot()?.itemstack()
    }

    /// Puts a stack in the player's inventory; `false` if there is no room.
    pub fn give(&self, stack: &ItemStack) -> bool {
        self.inventory_manager().try_give_itemstack(stack)
    }
}

impl ServerPlayer {
    /// Writes a line in the player's general chat.
    pub fn tell(&self, message: &str) {
        self.send_message(
            GlobalConstants::general_chat_group(),
            message,
            ChatType::Notification,
        );
    }
}

impl Api {
    /// The server's API, when this code runs on the server:
    /// `if let Some(server) = api.as_server()`.
    pub fn as_server(&self) -> Option<ServerApi> {
        self.cast()
    }

    /// The client's API, when this code runs on the client.
    pub fn as_client(&self) -> Option<ClientApi> {
        self.cast()
    }

    /// The mod system of this type, if it is loaded on this side.
    pub fn system<T: RustClass>(&self) -> Option<Rc<T>> {
        let name = class_of::<T>().to_string();
        let system = self.mod_loader().mod_system(&name)?;
        T::of(&system)
    }
}

impl World {
    /// Your block entity at this position, if the one there is a `T`.
    pub fn block_entity<T: RustClass>(&self, at: BlockPos) -> Option<Rc<T>> {
        let entity = self.block_accessor().block_entity(at)?;
        T::of(&entity)
    }
}

impl Entity {
    /// Whether the entity's code fits a pattern such as `"game:drifter-*"`.
    pub fn matches(&self, pattern: &str) -> bool {
        self.code()
            .is_some_and(|code| wildcard(pattern, &code.to_string()))
    }

    /// The player this entity is, on the server.
    pub fn server_player(&self) -> Option<ServerPlayer> {
        self.cast::<EntityPlayer>()?.player()?.cast()
    }
}

fn wildcard(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(mut rest) = parts.next().and_then(|first| text.strip_prefix(first)) else {
        return false;
    };
    let mut parts = parts.peekable();
    if parts.peek().is_none() {
        return rest.is_empty();
    }
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return rest.ends_with(part);
        }
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::wildcard;

    #[test]
    fn patterns_fit_as_the_game_writes_them() {
        assert!(wildcard("game:drifter-*", "game:drifter-normal"));
        assert!(wildcard("game:*-granite", "game:rock-granite"));
        assert!(wildcard("*:stick", "game:stick"));
        assert!(wildcard("game:stick", "game:stick"));
        assert!(!wildcard("game:stick", "game:sticks"));
        assert!(!wildcard("game:drifter-*", "game:bowtorn-surface"));
        assert!(!wildcard("game:a*a", "game:a"));
    }
}
