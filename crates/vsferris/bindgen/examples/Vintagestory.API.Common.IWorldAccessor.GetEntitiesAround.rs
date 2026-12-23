# use vsferris::prelude::*;
# fn demo(world: World, at: Vec3d) {
// Everything within 8 blocks, and 3 up or down.
for entity in world.entities_around(at, 8.0, 3.0).iter() {
    if entity.matches("game:drifter-*") {
        entity.die();
    }
}
# }
