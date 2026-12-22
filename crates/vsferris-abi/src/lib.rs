//! The boundary between a Rust mod and the C# host compiled into the same DLL.
//!
//! Both sides are generated or built from this crate: [`Op`] names every request a mod can make,
//! and [`Writer`] and [`Reader`] define how values are laid out. The C# counterpart of the codec
//! is `Wire.cs` in the `vsferris` command-line tool.

mod codec;

pub use codec::{Reader, Writer};

macro_rules! operations {
    ($($name:ident),+ $(,)?) => {
        /// A request from the mod to the host.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(i32)]
        pub enum Op {
            $($name),+
        }

        impl Op {
            /// Every operation, in discriminant order.
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),+];
        }
    };
}

operations![
    Log,
    Subscribe,
    RegisterCommand,
    RegisterTickListener,
    RegisterCallback,
    Unregister,
    RegisterCollectibleBehavior,
    RegisterBlockBehavior,
    RegisterEntityBehavior,
    BlockCode,
    SetBlock,
    BreakBlock,
    SpawnEntity,
    SpawnItem,
    EntitiesAround,
    OnlinePlayers,
    PlaySound,
    HourOfDay,
    SpawnPosition,
    EntityCode,
    EntityPosition,
    EntityAlive,
    EntityHealth,
    EntitySetHealth,
    EntityDamage,
    EntityDie,
    EntityTeleport,
    EntityAttribute,
    EntitySetAttribute,
    PlayerName,
    PlayerEntity,
    PlayerSendMessage,
    PlayerHeldItem,
    PlayerReplaceHeldItem,
    PlayerGiveItem,
    PlayerHasPrivilege,
    ConfigRead,
    ConfigWrite,
    SaveDataGet,
    SaveDataSet,
    RegisterChannel,
    SendToPlayer,
    Broadcast,
    SendToServer,
];

/// Identifies the operation list, so a host never runs a mod built against a different one.
pub const fn fingerprint() -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut name = 0;
    while name < Op::NAMES.len() {
        let bytes = Op::NAMES[name].as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            hash = (hash ^ bytes[i] as u32).wrapping_mul(0x0100_0193);
            i += 1;
        }
        hash = (hash ^ 0x2c).wrapping_mul(0x0100_0193);
        name += 1;
    }
    hash
}
