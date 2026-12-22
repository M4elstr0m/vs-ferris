//! What no server test can prove: screens, keys, rendering, sounds and everything that needs a
//! connected player. Run `just client-check`; after a few seconds in the world the chat and the
//! log say what worked, in lines starting `CLIENTCHECK`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use vsferris::api::client::{EnumRenderStage, GlKeys, IRenderer};
use vsferris::prelude::*;

const PING: Channel<Ping> = Channel::new("clientcheck:ping");
const PONG: Channel<Pong> = Channel::new("clientcheck:pong");
const KEY: &str = "clientcheck";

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
    fn start(&self, api: ICoreAPI) {
        PING.register(&api);
        PONG.register(&api);
    }

    fn start_server_side(&self, api: ICoreServerAPI) {
        PING.on_client_message(&api, |player, Ping| {
            PONG.send_to(
                &player,
                &Pong {
                    results: check_player(&player),
                },
            );
        });
    }

    fn start_client_side(&self, api: ICoreClientAPI) {
        let results = Results::default();

        let frames = Rc::new(Cell::new(0u32));
        let renderer = Frames {
            drawn: Rc::clone(&frames),
        };
        let renderer = renderer.instantiate().cast::<IRenderer>();
        note(&results, "a renderer made in Rust", renderer.is_some());
        if let Some(renderer) = renderer {
            api.event()
                .register_renderer(&renderer, EnumRenderStage::Ortho);
        }

        let answers = Rc::clone(&results);
        PONG.on_server_message(&api, move |pong| {
            note(&answers, "a message to the server and back", true);
            answers.borrow_mut().extend(pong.results);
        });

        let pressed = Rc::new(Cell::new(false));
        api.input()
            .register_hot_key(KEY, "Client check: close the panel", GlKeys::K);
        let hud = Board.instantiate(api.clone());
        let board = hud.clone();
        api.input().set_hot_key_handler(KEY, move |_| {
            pressed.set(true);
            board.try_close();
            true
        });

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

// The server's half of what needs a player.
fn check_player(player: &IServerPlayer) -> Vec<(String, bool)> {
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

fn report(api: &ICoreClientAPI, results: &[(String, bool)]) {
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
struct Frames {
    drawn: Rc<Cell<u32>>,
}

#[vsferris::class]
impl Frames {}

#[vsferris::implements(IRenderer)]
impl Frames {
    fn on_render_frame(&self, _delta_time: f32, _stage: EnumRenderStage) {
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

struct Board;

#[vsferris::class(HudElement)]
impl Board {
    fn new(_api: ICoreClientAPI) -> Self {
        Self
    }

    fn on_gui_opened(&self, this: &HudElement) {
        this.base().on_gui_opened();
        let Some(api) = client_api() else { return };
        let panel = Panel::new("clientcheck:board")
            .title("Client check")
            .text("If you can read this, screens work. K closes it.")
            .compose(&api);
        if let Some(panel) = panel {
            this.set_single_composer(&panel);
        }
    }
}

#[vsferris::test]
fn the_server_side_loads() {}
