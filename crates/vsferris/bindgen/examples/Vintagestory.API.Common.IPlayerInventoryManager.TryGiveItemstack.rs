# use vsferris::prelude::*;
# fn demo(player: Player, sword: ItemStack) {
// `false` when there is no room for it.
let taken = player.inventory_manager().try_give_itemstack(&sword);
# }
