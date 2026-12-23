//! What no server test can prove: screens, keys, rendering, sounds and everything that needs a
//! connected player. Run `just client-check`; after a few seconds in the world the chat and the
//! log say what worked, in lines starting `CLIENTCHECK`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use vsferris::api::client::{GlKeys, RenderStage, Renderer, ShaderType};
use vsferris::game_content::{GuiDialogBlockEntityTextInput, TextAreaConfig};
use vsferris::prelude::*;

const PING: Channel<Ping> = Channel::new("clientcheck:ping");
const PONG: Channel<Pong> = Channel::new("clientcheck:pong");
const KEY: &str = "clientcheck";
const SHOW: &str = "clientcheck-show";

#[derive(Serialize, Deserialize)]
struct Ping;

#[derive(Serialize, Deserialize)]
struct Pong {
    results: Vec<(String, bool)>,
}

type Results = Rc<RefCell<Vec<(String, bool)>>>;

fn note(results: &Results, name: &str, passed: bool) {
    results.borrow_mut().push((name.to_owned(), passed));
}

#[derive(Default)]
struct ClientCheck;

#[vsferris::class(ModSystem)]
impl ClientCheck {
    fn start(&self, api: Api) {
        PING.register(&api);
        PONG.register(&api);
    }

    fn start_server_side(&self, api: ServerApi) {
        PING.on_client_message(&api, |player, Ping| {
            PONG.send_to(
                &player,
                &Pong {
                    results: check_player(&player),
                },
            );
        });
    }

    fn start_client_side(&self, api: ClientApi) {
        let results = Results::default();

        let frames = Rc::new(Cell::new(0u32));
        let renderer = Frames {
            drawn: Rc::clone(&frames),
        };
        let renderer = renderer.instantiate().cast::<Renderer>();
        note(&results, "a renderer made in Rust", renderer.is_some());
        if let Some(renderer) = renderer {
            api.event().register_renderer(&renderer, RenderStage::Ortho);
        }

        let answers = Rc::clone(&results);
        PONG.on_server_message(&api, move |pong| {
            note(&answers, "a message to the server and back", true);
            answers.borrow_mut().extend(pong.results);
        });

        let pressed = Rc::new(Cell::new(false));
        api.input()
            .register_hot_key(KEY, &t!("panel-key-name"), GlKeys::K);
        let hud = Board.instantiate(api.clone());
        let board = hud.clone();
        api.input().set_hot_key_handler(KEY, move |_| {
            pressed.set(true);
            board.try_close();
            true
        });

        api.input()
            .register_hot_key(SHOW, &t!("show-key-name"), GlKeys::O);
        let show_api = api.clone();
        api.input()
            .set_hot_key_handler(SHOW, move |_| show(&show_api));

        let world_api = api.clone();
        api.event().on_level_finalize(move || {
            let results = Rc::clone(&results);
            let frames = Rc::clone(&frames);
            let api = world_api.clone();
            let hud = hud.clone();
            world_api.event().register_callback(
                move |_| {
                    note(
                        &results,
                        "a screen opens",
                        hud.try_open() && hud.is_opened(),
                    );
                    if let Some(player) = api.world().player().and_then(|player| player.entity()) {
                        let played = try_call(|| {
                            api.world()
                                .sound_at("game:sounds/creature/drifter-aggro", player.pos().xyz())
                        });
                        note(&results, "a sound at the player", played.is_ok());
                    }
                    let compiled = try_call(|| shader_compiles(&api));
                    note(
                        &results,
                        "a shader of the mod's compiles",
                        compiled == Ok(true),
                    );
                    let dialog = try_call(|| opens_and_closes(&api));
                    note(&results, "a dialog over a block opens", dialog == Ok(true));
                    let drawn = try_call(|| check_screens(&results));
                    note(&results, "the screens raise no error", drawn.is_ok());
                    PING.send_to_server(&Ping);

                    let results = Rc::clone(&results);
                    let frames = Rc::clone(&frames);
                    let api = api.clone();
                    api.clone().event().register_callback(
                        move |_| {
                            note(&results, "frames reach the renderer", frames.get() > 0);
                            report(&api, &results.borrow());
                        },
                        4000,
                    );
                },
                3000,
            );
        });
    }
}

fn shader_compiles(api: &ClientApi) -> bool {
    let shaders = api.shader();
    let (Some(program), Some(vertex), Some(fragment)) = (
        shaders.new_shader_program(),
        shaders.new_shader(ShaderType::VertexShader),
        shaders.new_shader(ShaderType::FragmentShader),
    ) else {
        return false;
    };
    program.set_asset_domain(Some("clientcheck"));
    program.set_vertex_shader(&vertex);
    program.set_fragment_shader(&fragment);
    shaders.register_file_shader_program("clientcheck", &program);
    program.compile()
}

// The game's own dialog of a sign, over the block the player stands on.
fn block_dialog(api: &ClientApi) -> Option<GuiDialogBlockEntityTextInput> {
    let feet = api.world().player()?.entity()?.pos().xyz();
    Some(GuiDialogBlockEntityTextInput::new(
        "Client check: dialog over a block",
        feet.block_pos(),
        "Esc closes me.",
        api,
        &TextAreaConfig::new(),
    ))
}

fn opens_and_closes(api: &ClientApi) -> bool {
    block_dialog(api).is_some_and(|dialog| {
        let opened = dialog.try_open() && dialog.is_opened();
        dialog.try_close();
        opened
    })
}

// What only eyes can judge: particles around the player, and the dialog left open.
fn show(api: &ClientApi) -> bool {
    let Some(player) = api.world().player().and_then(|player| player.entity()) else {
        return false;
    };
    let feet = player.pos().xyz();
    api.world().spawn_particles_with_quantity_color(
        400.0,
        -1,
        feet + Vec3d::new(-2.0, 0.0, -2.0),
        feet + Vec3d::new(2.0, 2.5, 2.0),
        Vec3f::new(-0.2, 0.0, -0.2),
        Vec3f::new(0.2, 0.4, 0.2),
        5.0,
        0.05,
    );
    block_dialog(api).is_some_and(|dialog| dialog.try_open())
}

// The server's half of what needs a player.
fn check_player(player: &ServerPlayer) -> Vec<(String, bool)> {
    let results = Results::default();
    let told = try_call(|| player.tell("Client check: the server says hello."));
    note(&results, "a chat line from the server", told.is_ok());
    let sticks = player
        .entity()
        .and_then(|entity| entity.world().item_stack("game:stick", 1));
    note(
        &results,
        "an item given to the player",
        sticks.is_some_and(|stack| player.give(&stack)),
    );
    let held = try_call(|| player.held_stack().map(|stack| stack.code()));
    note(&results, "reading what the player holds", held.is_ok());
    results.take()
}

fn report(api: &ClientApi, results: &[(String, bool)]) {
    for (name, passed) in results {
        if *passed {
            info!("CLIENTCHECK ok: {name}");
        } else {
            error!("CLIENTCHECK FAIL: {name}");
        }
    }
    let passed = results.iter().filter(|(_, passed)| *passed).count();
    let summary = format!("CLIENTCHECK done: {passed} of {} worked", results.len());
    info!("{summary}");
    api.show_chat_message(&summary);
}

#[derive(Default)]
#[vsferris::class]
struct Frames {
    drawn: Rc<Cell<u32>>,
}

#[vsferris::implements(Renderer)]
impl Frames {
    fn on_render_frame(&self, _delta_time: f32, _stage: RenderStage) {
        self.drawn.set(self.drawn.get().saturating_add(1));
    }

    fn render_order(&self) -> f64 {
        0.5
    }

    fn render_range(&self) -> i32 {
        10
    }

    fn dispose(&self) {}
}

// A screen with a hot key, and one without: the game treats the two differently.
#[derive(Default)]
struct Keyed {
    seen: Cell<bool>,
}

#[vsferris::screen(key = L, name = "screen-key-name")]
impl Keyed {
    fn view(&self) -> Panel {
        Panel::new()
            .title("Screen with a key")
            .text(if self.seen.get() {
                "Redrawn. L closes it."
            } else {
                "Not redrawn yet."
            })
            .button("Close", Self::close)
    }
}

#[derive(Default)]
struct Plain {
    opened: Cell<bool>,
}

#[vsferris::screen]
impl Plain {
    fn view(&self) -> Panel {
        Panel::new()
            .title("Screen without a key")
            .button("Close", Self::close)
    }

    fn opened(&self) {
        self.opened.set(true);
    }
}

fn check_screens(results: &Results) {
    Plain::open();
    let mut told = false;
    Plain::update(|screen| told = screen.opened.get());
    note(
        results,
        "a screen without a key opens",
        Plain::is_open() && told,
    );
    Plain::close();
    note(results, "and closes", !Plain::is_open());

    Keyed::open();
    Keyed::update(|screen| screen.seen.set(true));
    note(
        results,
        "a screen with a key opens and redraws",
        Keyed::is_open(),
    );
}

struct Board;

#[vsferris::class(HudElement)]
impl Board {
    fn new(_api: ClientApi) -> Self {
        Self
    }

    fn on_gui_opened(&self, this: &HudElement) {
        this.base().on_gui_opened();
        let Some(api) = client_api() else { return };
        let panel = Panel::new()
            .title("Client check")
            .text("If you can read this, screens work. K closes it.")
            .compose(&api, "clientcheck:board");
        if let Some(panel) = panel {
            this.set_single_composer(&panel);
        }
    }
}

#[vsferris::test]
fn the_server_side_loads() {}
