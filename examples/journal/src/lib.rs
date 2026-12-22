//! A screen, a hot key, the network and the save game: the server counts the drifters players
//! slay, and `J` asks it for the tally.

use std::cell::Cell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use vsferris::api::client::GlKeys;
use vsferris::api::config::Lang;
use vsferris::prelude::*;
use vsferris::storage;

const ASK: Channel<Ask> = Channel::new("journal:ask");
const TALLY: Channel<Tally> = Channel::new("journal:tally");
const KEY: &str = "journal";

#[derive(Serialize, Deserialize)]
struct Ask;

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
struct Tally {
    slain: u32,
}

#[derive(Default)]
struct Journal {
    tally: Rc<Cell<Tally>>,
}

#[vsferris::class(ModSystem)]
impl Journal {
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
            if by_player && is_foe(&victim) {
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
            .register_hot_key(KEY, &Lang::get("journal:hotkey", &[]), GlKeys::J);
        api.input().set_hot_key_handler(KEY, move |_| {
            if !dialog.try_close() {
                dialog.try_open();
            }
            true
        });
    }
}

fn is_foe(entity: &Entity) -> bool {
    entity
        .code()
        .is_some_and(|code| code.to_string().starts_with("game:drifter-"))
}

fn record(tally: Tally) -> Tally {
    Tally {
        slain: tally.slain + 1,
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
            Some(tally) => Lang::get("journal:slain", &[tally.slain.into()]),
            None => Lang::get("journal:waiting", &[]),
        };
        let close = this.clone();
        let panel = Panel::new("journal:screen")
            .title(&Lang::get("journal:title", &[]))
            .text(&line)
            .button(&Lang::get("journal:close", &[]), move || {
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

#[vsferris::test]
fn a_kill_counts_and_the_tally_is_kept() {
    let next = record(Tally { slain: 2 });
    storage::save("journal-test", &next);
    let kept: Tally = storage::load("journal-test").expect("kept in the save game");
    assert_eq!(kept.slain, 3);
}

#[vsferris::test]
fn drifters_are_foes(api: ICoreServerAPI) {
    let at = api.world().default_spawn_position().xyz();
    let drifter = api
        .world()
        .spawn_creature("game:drifter-normal", at)
        .expect("a drifter");
    assert!(is_foe(&drifter));
    drifter.die();
}
