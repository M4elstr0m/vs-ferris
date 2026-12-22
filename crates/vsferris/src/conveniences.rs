// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What C# gets from implicit conversions and operators.

use crate::api::common::entities::Entity;
use crate::api::common::{
    AssetLocation, EnumChatType, IPlayer, IWorldAccessor, ItemStack, TextCommandResult,
};
use crate::api::config::GlobalConstants;
use crate::api::server::IServerPlayer;
use crate::math::Vec3d;
use crate::rt::null;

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

impl IWorldAccessor {
    /// A stack of the item or block with this code, if there is one.
    pub fn item_stack(&self, code: &str, size: i32) -> Option<ItemStack> {
        match self.get_item(code) {
            Some(item) => Some(ItemStack::new_with_item_and_stacksize(&item, size)),
            None => self
                .get_block(code)
                .map(|block| ItemStack::new_with_block_and_stacksize(&block, size)),
        }
    }

    /// Drops a stack on the ground.
    pub fn drop_stack(&self, stack: &ItemStack, at: Vec3d) {
        self.spawn_item_entity_by_position(stack, at);
    }

    /// Puts a new creature of this type, such as `"game:drifter-normal"`, into the world.
    pub fn spawn_creature(&self, code: &str, at: Vec3d) -> Option<Entity> {
        let kind = self.get_entity_type(code)?;
        let creature = self.class_registry().create_entity(&kind);
        creature.pos().set_pos_of_vec3d(at);
        self.spawn_entity(&creature);
        Some(creature)
    }

    /// Plays a sound, such as `"game:sounds/creature/drifter-aggro"`, to all who are near.
    pub fn sound_at(&self, sound: &str, at: Vec3d) {
        self.play_sound_at_with_location_posx_posy(sound, at.x, at.y, at.z);
    }
}

impl IPlayer {
    /// What the player holds in the selected hotbar slot.
    pub fn held_stack(&self) -> Option<ItemStack> {
        self.inventory_manager().active_hotbar_slot()?.itemstack()
    }

    /// Puts a stack in the player's inventory; `false` if there is no room.
    pub fn give(&self, stack: &ItemStack) -> bool {
        self.inventory_manager().try_give_itemstack(stack)
    }
}

impl IServerPlayer {
    /// Writes a line in the player's general chat.
    pub fn tell(&self, message: &str) {
        self.send_message(
            GlobalConstants::general_chat_group(),
            message,
            EnumChatType::Notification,
        );
    }
}
