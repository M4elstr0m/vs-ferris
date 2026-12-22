use std::rc::Rc;

use vsferris_abi::{Op, Writer};

use crate::host;
use crate::player::Player;
use crate::runtime::{Shared, add_handler};

/// The privileges the base game defines.
pub mod privilege {
    /// Held by every player who may chat.
    pub const CHAT: &str = "chat";
    /// May use creative tools.
    pub const GAMEMODE: &str = "gamemode";
    /// May give items and change the world.
    pub const GIVE: &str = "give";
    /// Full control of the server.
    pub const CONTROL_SERVER: &str = "controlserver";
}

/// Who ran a command and with what.
#[derive(Clone, Debug)]
pub struct CommandCall {
    /// The player, or `None` for the server console.
    pub caller: Option<Player>,
    /// The words typed after the command name.
    pub args: Vec<String>,
}

/// The answer shown to whoever ran a command.
#[derive(Clone, Debug)]
pub struct TextCommandResult {
    success: bool,
    message: String,
}

impl TextCommandResult {
    /// The command worked.
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: message.into(),
        }
    }

    /// The command failed.
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            success: false,
            message: message.into(),
        }
    }
}

/// A chat command being defined. Nothing is registered until [`ChatCommand::handle_with`].
#[must_use = "call handle_with to register the command"]
pub struct ChatCommand<M> {
    system: Rc<Shared<M>>,
    name: String,
    description: String,
    privilege: String,
}

impl<M: 'static> ChatCommand<M> {
    pub(crate) fn new(system: Rc<Shared<M>>, name: &str) -> Self {
        Self {
            system,
            name: name.to_owned(),
            description: name.to_owned(),
            privilege: privilege::CHAT.to_owned(),
        }
    }

    /// Text shown by `/help`.
    pub fn with_description(mut self, description: &str) -> Self {
        self.description = description.to_owned();
        self
    }

    /// Restricts who may run it. The default is [`privilege::CHAT`].
    pub fn requires_privilege(mut self, privilege: &str) -> Self {
        self.privilege = privilege.to_owned();
        self
    }

    /// Registers the command with a method of your mod.
    pub fn handle_with(self, handler: impl Fn(&mut M, CommandCall) -> TextCommandResult + 'static) {
        let system = self.system;
        let id = add_handler(move |reader| {
            let call = CommandCall {
                caller: reader.read_bool().then(|| Player::read(reader)),
                args: (0..reader.read_u32())
                    .map(|_| reader.read_string())
                    .collect(),
            };
            system.with(|system| {
                let result = handler(system, call);
                Writer::new()
                    .bool(result.success)
                    .str(&result.message)
                    .into_bytes()
            })
        });
        host::send(
            Op::RegisterCommand,
            Writer::new()
                .u32(id)
                .str(&self.name)
                .str(&self.description)
                .str(&self.privilege),
        );
    }
}
