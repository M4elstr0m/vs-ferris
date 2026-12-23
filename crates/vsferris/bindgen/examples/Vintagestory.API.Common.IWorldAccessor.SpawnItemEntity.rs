# use vsferris::prelude::*;
# fn demo(world: World, at: Vec3d) {
if let Some(sticks) = world.item_stack("game:stick", 4) {
    world.spawn_item_entity_by_position(&sticks, at);
}
# }
