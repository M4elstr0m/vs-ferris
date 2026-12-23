# use vsferris::prelude::*;
# fn demo(world: World, at: BlockPos) {
if let Some(granite) = world.block("game:rock-granite") {
    world.block_accessor().set_block(granite.block_id(), at);
}
# }
