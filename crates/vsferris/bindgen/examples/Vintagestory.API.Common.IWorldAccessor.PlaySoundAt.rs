# use vsferris::prelude::*;
# fn demo(world: World, at: Vec3d) {
// Plays assets/mymod/sounds/horn.ogg for everyone nearby.
world.play_sound_at_xyz("mymod:sounds/horn", at.x, at.y, at.z);
# }
