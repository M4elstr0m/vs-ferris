use std::cell::Cell;

use vsferris::prelude::*;

#[vsferris::message]
struct Press {}

#[vsferris::message]
struct Presses {
    total: u32,
}

/// The server's side: it keeps the count, in the save.
#[derive(Default, Saved)]
struct Server {
    total: Cell<u32>,
}

#[vsferris::class(ModSystem)]
impl Server {
    #[on_message]
    fn press(&self, player: ServerPlayer, _press: Press) {
        self.total.set(self.total.get() + 1);
        let total = self.total.get();
        Presses { total }.send_to(&player);
    }
}

/// The client's side: `K` opens it and closes it.
#[derive(Default)]
struct Counter {
    total: Cell<u32>,
}

#[vsferris::screen(key = K, name = "$id:hotkey")]
impl Counter {
    fn view(&self) -> Panel {
        Panel::new()
            .title(t!("title"))
            .text(t!("total", self.total.get()))
            .button(t!("press"), || Press {}.send_to_server())
            .button(t!("close"), Self::close)
    }
}

#[vsferris::on_message]
fn show(presses: Presses) {
    Counter::update(|screen| screen.total.set(presses.total));
}

// `vsferris test` has no client: it sends what the button sends.
#[vsferris::test]
async fn the_server_counts_presses(test: Test) {
    let player = test.join("Ferris").await;
    player.send(&Press {}).await;
    assert_eq!(player.receive::<Presses>().await.total, 1);
}
