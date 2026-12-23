use vsferris::prelude::*;

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&t!("greeting", player.name()));
}

#[vsferris::command("hello", "$id:command-hello")]
fn hello() -> String {
    t!("hello-world")
}

// `vsferris test` runs this inside the game.
#[vsferris::test]
async fn a_player_is_greeted_and_says_hello(test: Test) {
    let ferris = test.join("Ferris").await;
    ferris.hears("Hello, Ferris!").await;
    ferris.say("/hello").await;
    ferris.hears("Hello, world!").await;
}
