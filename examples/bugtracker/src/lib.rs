//! A screen, a hot key, messages and saved state: the server counts the bugs players
//! squash, and `J` asks it for the tally. The game's drifters stand in for bugs.

use std::cell::{Cell, RefCell};

use vsferris::api::client::GlKeys;
use vsferris::prelude::*;

const KEY: &str = "bugtracker";

#[vsferris::message]
struct Ask {}

#[vsferris::message]
struct Tally {
    squashed: u32,
}

#[derive(Default, Saved)]
struct BugTracker {
    squashed: Cell<u32>,
    #[saved(skip)]
    dialog: RefCell<Option<GuiDialog>>,
}

#[vsferris::class(ModSystem)]
impl BugTracker {
    #[on(entity_death)]
    fn count(&self, victim: Entity, cause: Option<DamageSource>) {
        let by_player = cause
            .and_then(|cause| cause.get_cause_entity())
            .is_some_and(|killer| killer.is::<EntityPlayer>());
        if by_player && is_bug(&victim) {
            self.squashed.set(self.squashed.get() + 1);
        }
    }

    #[on_message]
    fn answer(&self, player: ServerPlayer, _ask: Ask) {
        let squashed = self.squashed.get();
        Tally { squashed }.send_to(&player);
    }

    #[on_message]
    fn show(&self, tally: Tally) {
        if let Some(dialog) = &*self.dialog.borrow()
            && let Some(screen) = dialog.rust_state::<Screen>()
        {
            screen.tally.set(Some(tally.squashed));
            screen.draw(dialog);
        }
    }

    fn start_client_side(&self, api: ClientApi) {
        let dialog = Screen::default().instantiate(api.clone());
        *self.dialog.borrow_mut() = Some(dialog.clone());

        api.input().register_hot_key(KEY, &t!("hotkey"), GlKeys::J);
        api.input().set_hot_key_handler(KEY, move |_| {
            if !dialog.try_close() {
                dialog.try_open();
            }
            true
        });
    }
}

fn is_bug(entity: &Entity) -> bool {
    entity.matches("game:drifter-*")
}

#[derive(Default)]
struct Screen {
    tally: Cell<Option<u32>>,
}

impl Screen {
    fn draw(&self, this: &GuiDialog) {
        let Some(api) = client_api() else { return };
        let line = match self.tally.get() {
            Some(squashed) => t!("squashed", squashed),
            None => t!("waiting"),
        };
        let close = this.clone();
        let panel = Panel::new("bugtracker:screen")
            .title(&t!("title"))
            .text(&line)
            .button(&t!("close"), move || {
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
    fn new(_api: ClientApi) -> Self {
        Self::default()
    }

    fn toggle_key_combination_code(&self) -> String {
        KEY.to_owned()
    }

    fn on_gui_opened(&self, this: &GuiDialog) {
        this.base().on_gui_opened();
        self.draw(this);
        Ask {}.send_to_server();
    }
}

// The whole way round but the screen itself: a player squashes a bug, then asks as `J` does.
#[vsferris::test(timeout = 60)]
async fn squashing_a_bug_shows_in_the_tally(test: Test) {
    let player = test.join("Ferris").await;
    player.send(&Ask {}).await;
    let before = player.receive::<Tally>().await.squashed;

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

    player.send(&Ask {}).await;
    assert_eq!(player.receive::<Tally>().await.squashed, before + 1);
}
