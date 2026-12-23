# use vsferris::prelude::*;
# fn demo(entity: Entity) {
use vsferris::api::common::DamageType;

let blow = DamageSource::new();
blow.set_type(DamageType::BluntAttack);
entity.receive_damage(&blow, 2.0);
# }
