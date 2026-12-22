//! A screen, a hot key, the network and the save game: the server counts the bugs players
//! squash, and `J` asks it for the tally. The game's drifters stand in for bugs.

use std::cell::Cell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use vsferris::api::client::GlKeys;
use vsferris::api::config::Lang;
use vsferris::prelude::*;
use vsferris::storage;

const ASK: Channel<Ask> = Channel::new("bugtracker:ask");
const TALLY: Channel<Tally> = Channel::new("bugtracker:tally");
const KEY: &str = "bugtracker";

#[derive(Serialize, Deserialize)]
struct Ask;

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
struct Tally {
    squashed: u32,
}

#[derive(Default)]
struct BugTracker {
    tally: Rc<Cell<Tally>>,
}

#[vsferris::class(ModSystem)]
impl BugTracker {
    fn start(&self, api: ICoreAPI) {
        ASK.register(&api);
        TALLY.register(&api);
    }

    fn start_server_side(&self, api: ICoreServerAPI) {
        self.tally.set(storage::load(KEY).unwrap_or_default());

        let tally = Rc::clone(&self.tally);
        api.event().on_entity_death(move |victim, cause| {
            let by_player = cause
                .and_then(|cause| cause.get_cause_entity())
                .is_some_and(|killer| killer.is::<EntityPlayer>());
            if by_player && is_bug(&victim) {
                tally.set(record(tally.get()));
                storage::save(KEY, &tally.get());
            }
        });

        let tally = Rc::clone(&self.tally);
        ASK.on_client_message(&api, move |player, Ask| {
            TALLY.send_to(&player, &tally.get())
        });
    }

    fn start_client_side(&self, api: ICoreClientAPI) {
        let screen = Screen::default();
        let shown = Rc::clone(&screen.tally);
        let dialog = screen.instantiate(api.clone());

        let refresh = dialog.clone();
        TALLY.on_server_message(&api, move |tally| {
            shown.set(Some(tally));
            if let Some(screen) = refresh.rust_state::<Screen>() {
                screen.draw(&refresh);
            }
        });

        api.input()
            .register_hot_key(KEY, &Lang::get("bugtracker:hotkey", &[]), GlKeys::J);
        api.input().set_hot_key_handler(KEY, move |_| {
            if !dialog.try_close() {
                dialog.try_open();
            }
            true
        });
    }
}

fn is_bug(entity: &Entity) -> bool {
    entity
        .code()
        .is_some_and(|code| code.to_string().starts_with("game:drifter-"))
}

fn record(tally: Tally) -> Tally {
    Tally {
        squashed: tally.squashed + 1,
    }
}

#[derive(Default)]
struct Screen {
    tally: Rc<Cell<Option<Tally>>>,
}

impl Screen {
    fn draw(&self, this: &GuiDialog) {
        let Some(api) = client_api() else { return };
        let line = match self.tally.get() {
            Some(tally) => Lang::get("bugtracker:squashed", &[tally.squashed.into()]),
            None => Lang::get("bugtracker:waiting", &[]),
        };
        let close = this.clone();
        let panel = Panel::new("bugtracker:screen")
            .title(&Lang::get("bugtracker:title", &[]))
            .text(&line)
            .button(&Lang::get("bugtracker:close", &[]), move || {
                close.try_close();
            })
            .compose(&api);
        if let Some(panel) = panel {
            this.set_single_composer(&panel);
        }
    }
}

#[vsferris::class(GuiDialog)]
impl Screen {
    fn new(_api: ICoreClientAPI) -> Self {
        Self::default()
    }

    fn toggle_key_combination_code(&self) -> String {
        KEY.to_owned()
    }

    fn on_gui_opened(&self, this: &GuiDialog) {
        this.base().on_gui_opened();
        self.draw(this);
        ASK.send_to_server(&Ask);
    }
}

// The whole way round but the screen itself: a player squashes a bug, then asks as `J` does.
#[vsferris::test(timeout = 60)]
async fn squashing_a_bug_shows_in_the_tally(test: Test) {
    let player = test.join("Ferris").await;
    player.send(ASK, &Ask).await;
    let before = player.receive(TALLY).await.squashed;

    let world = test.api().world();
    player.hold(
        &world
            .item_stack("game:blade-falx-iron", 1)
            .expect("a blade"),
    );
    let bug = world
        .spawn_creature(
            "game:drifter-normal",
            player.position() + Vec3d::new(1.5, 0.0, 0.0),
        )
        .expect("a drifter");
    while bug.alive() {
        player.move_to(bug.pos().xyz()).await;
        player.attack(&bug).await;
        test.ticks(20).await;
    }

    player.send(ASK, &Ask).await;
    assert_eq!(player.receive(TALLY).await.squashed, before + 1);
}
