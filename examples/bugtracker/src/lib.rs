//! A screen, a hot key, messages and saved state: the server counts the bugs players
//! squash, and `J` asks it for the tally. The game's drifters stand in for bugs.

use std::cell::Cell;

use vsferris::prelude::*;

// ANCHOR: messages
#[vsferris::message]
struct Ask {}

#[vsferris::message]
struct Tally {
    squashed: u32,
}
// ANCHOR_END: messages

// ANCHOR: state
#[derive(Default, Saved)]
struct BugTracker {
    squashed: Cell<u32>,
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
}

fn is_bug(entity: &Entity) -> bool {
    entity.matches("game:drifter-*")
}
// ANCHOR_END: state

// ANCHOR: screen
#[derive(Default)]
struct Tracker {
    squashed: Cell<Option<u32>>,
}

#[vsferris::screen(key = J, name = "bugtracker:hotkey")]
impl Tracker {
    fn view(&self) -> Panel {
        let line = match self.squashed.get() {
            Some(squashed) => t!("squashed", squashed),
            None => t!("waiting"),
        };
        Panel::new()
            .title(t!("title"))
            .text(line)
            .button(t!("close"), Self::close)
    }

    fn opened(&self) {
        Ask {}.send_to_server();
    }
}

#[vsferris::on_message]
fn show(tally: Tally) {
    Tracker::update(|screen| screen.squashed.set(Some(tally.squashed)));
}
// ANCHOR_END: screen

// ANCHOR: test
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
// ANCHOR_END: test
