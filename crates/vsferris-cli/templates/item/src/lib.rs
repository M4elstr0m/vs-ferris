use vsferris::prelude::*;

/// The item of `assets/$id/itemtypes/gadget.json`, which says `"class": "Gadget"`.
#[derive(Default)]
struct Gadget;

#[vsferris::class(Item)]
impl Gadget {
    fn on_held_interact_start(
        &self,
        _slot: Option<ItemSlot>,
        by_entity: Option<EntityAgent>,
        _block: Option<BlockSelection>,
        _entity: Option<EntitySelection>,
        first: bool,
        handling: &mut HandHandling,
    ) {
        *handling = HandHandling::PreventDefault;
        if let Some(player) = by_entity.and_then(|entity| entity.server_player())
            && first
        {
            player.tell(&t!("used", player.name()));
        }
    }
}

#[vsferris::test]
async fn a_player_uses_it(test: Test) {
    let player = test.join("Ferris").await;
    let gadget = test.api().world().item_stack("$id:gadget", 1);
    player.hold(&gadget.expect("the gadget"));
    player.use_item().await;
    player.hears("Ferris used the gadget").await;
}
