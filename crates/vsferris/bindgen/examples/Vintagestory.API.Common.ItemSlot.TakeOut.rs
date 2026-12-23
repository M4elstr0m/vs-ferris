# use vsferris::prelude::*;
# fn demo(slot: ItemSlot) {
let one = slot.take_out(1);
// Without this the client keeps showing what was there.
slot.mark_dirty();
# }
