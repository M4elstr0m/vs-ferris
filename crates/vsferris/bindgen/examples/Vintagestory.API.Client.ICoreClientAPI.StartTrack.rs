# use vsferris::prelude::*;
# fn demo(client: ClientApi) {
// Plays assets/mymod/music/battle.ogg once, over tracks of a lower priority.
let track = client.play_track("mymod:battle", 10.0, SoundType::Music);
if track.is_none() {
    println!("a track of a higher priority is playing");
}
# }
