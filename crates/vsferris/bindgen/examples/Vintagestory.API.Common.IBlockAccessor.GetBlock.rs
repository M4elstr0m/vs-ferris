# use vsferris::prelude::*;
# fn demo(world: World, at: BlockPos) {
// What the player stands on.
let ground = world.block_accessor().block_by_pos(at.down());
println!("block {}", ground.block_id());
# }
