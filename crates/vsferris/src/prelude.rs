// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What most mods use; `use vsferris::prelude::*;`.

pub use crate::collections::{FastMap, FastSet, List, Map, Set};
pub use crate::math::{BlockPos, Vec3d, Vec3f, Vec3i};
pub use crate::network::Channel;
pub use crate::testing::{Test, TestPlayer};
pub use crate::ui::Panel;
pub use crate::{GameError, background, try_call};
pub use log::{debug, error, info, warn};

pub use crate::rt::{
    Arg, Object, ObjectType, RustClass, Type, class_of, client_api, null, server_api,
};
pub use crate::{Message, Saved, Screen, command, every, message, on, on_message, screen, t};

pub use crate::api::client::{CairoFont, ClientApi, GuiDialog, HudElement};
#[cfg(feature = "essentials")]
pub use crate::api::common::AiTaskBase;
pub use crate::api::common::entities::Entity;
pub use crate::api::common::entities::{EntityBehavior, EntityPos, EntityProperties};
pub use crate::api::common::{
    Api, AssetLocation, Block, BlockAccessor, BlockEntity, BlockSelection, EntityAgent,
    EntityPlayer, EntitySelection, Item, ItemSlot, ItemStack, ModSystem, Player,
    TextCommandCallingArgs, TextCommandResult, World,
};
pub use crate::api::common::{AppSide, ChatType, HandHandling, SoundType};
pub use crate::api::common::{
    BlockBehavior, BlockEntityBehavior, CollectibleBehavior, CollectibleObject, DamageSource,
    DamageType, DespawnReason, EnumDamageSource, Handling, InteractMode,
};
pub use crate::api::config::GlobalConstants;
pub use crate::api::datastructures::{ITreeAttribute, JsonObject, TreeAttribute};
pub use crate::api::math_tools::BlockFacing;
pub use crate::api::server::{ServerApi, ServerPlayer};
#[cfg(feature = "essentials")]
pub use crate::game_content::{AiTaskRegistry, EntityBehaviorHealth, EntityBehaviorTaskAi};
pub use crate::system::text::StringBuilder;
