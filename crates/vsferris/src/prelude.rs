// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What most mods use; `use vsferris::prelude::*;`.

pub use crate::collections::{List, Map, Set};
pub use crate::math::{BlockPos, Vec3d, Vec3f, Vec3i};
pub use crate::network::Channel;
pub use crate::testing::{Test, TestPlayer};
pub use crate::ui::Panel;
pub use crate::{GameError, background, try_call};
pub use log::{debug, error, info, warn};

pub use crate::rt::{Arg, Object, ObjectType, Type, class_of, client_api, null, on, server_api};

pub use crate::api::client::{CairoFont, GuiDialog, HudElement, ICoreClientAPI};
pub use crate::api::common::entities::Entity;
pub use crate::api::common::entities::{EntityBehavior, EntityPos, EntityProperties};
pub use crate::api::common::{
    AiTaskBase, BlockBehavior, BlockEntityBehavior, CollectibleBehavior, CollectibleObject,
    DamageSource, EnumDamageSource, EnumDamageType, EnumDespawnReason, EnumHandling,
};
pub use crate::api::common::{
    AssetLocation, Block, BlockEntity, BlockSelection, EntityAgent, EntityPlayer, EntitySelection,
    IBlockAccessor, ICoreAPI, IPlayer, IWorldAccessor, Item, ItemSlot, ItemStack, ModSystem,
    TextCommandCallingArgs, TextCommandResult,
};
pub use crate::api::common::{EnumAppSide, EnumChatType, EnumHandHandling};
pub use crate::api::config::GlobalConstants;
pub use crate::api::datastructures::{ITreeAttribute, JsonObject, TreeAttribute};
pub use crate::api::math_tools::BlockFacing;
pub use crate::api::server::{ICoreServerAPI, IServerPlayer};
#[cfg(feature = "essentials")]
pub use crate::game_content::{AiTaskRegistry, EntityBehaviorHealth, EntityBehaviorTaskAI};
pub use crate::system::text::StringBuilder;
