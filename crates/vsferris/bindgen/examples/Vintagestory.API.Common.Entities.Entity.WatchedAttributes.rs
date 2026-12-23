# use vsferris::prelude::*;
# fn demo(entity: Entity) {
// Saved with the entity, and sent to the clients that see it.
let attributes = entity.watched_attributes();
attributes.set_int("greetings", attributes.get_int("greetings") + 1);
# }
