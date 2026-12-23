# use vsferris::prelude::*;
# fn demo(api: ServerApi) {
// For what repeats from start to end, `#[vsferris::every]` is shorter.
let listener = api.event().register_game_tick_listener(|_| println!("another second"), 1000);
api.event().unregister_game_tick_listener(listener);
# }
