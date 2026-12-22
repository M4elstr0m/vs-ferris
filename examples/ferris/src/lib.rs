//! A creature with AI of its own: Ferris, a crab that goes after any bug it notices. The game's
//! drifters stand in for bugs. Spawn one with `/entity spawn ferris:crab 1`.

use std::cell::Cell;

use vsferris::prelude::*;

const SIGHT: f32 = 24.0;
const SPEED: f32 = 0.03;

#[derive(Default)]
struct FerrisMod;

#[vsferris::class(ModSystem)]
impl FerrisMod {
    fn start(&self, _api: ICoreAPI) {
        AiTaskRegistry::register::<HuntBugs>("huntbugs");
    }
}

/// The task the entity's JSON calls `huntbugs`.
#[derive(Default)]
struct HuntBugs {
    until_next_path: Cell<f32>,
}

#[vsferris::class(AiTaskBase)]
impl HuntBugs {
    fn should_execute(&self, this: &AiTaskBase) -> bool {
        this.entity()
            .is_some_and(|crab| nearest_bug(&crab).is_some())
    }

    fn start_execute(&self, this: &AiTaskBase) {
        this.base().start_execute();
        self.until_next_path.set(0.0);
    }

    fn continue_execute(&self, this: &AiTaskBase, delta_time: f32) -> bool {
        let Some(crab) = this.entity() else {
            return false;
        };
        let (Some(bug), Some(path)) = (nearest_bug(&crab), this.path_traverser()) else {
            return false;
        };
        self.until_next_path
            .set(self.until_next_path.get() - delta_time);
        if self.until_next_path.get() <= 0.0 {
            self.until_next_path.set(1.0);
            path.walk_towards(bug.pos().xyz(), SPEED, 1.5, || {}, || {});
        }
        true
    }

    fn finish_execute(&self, this: &AiTaskBase, cancelled: bool) {
        this.base().finish_execute(cancelled);
        if let Some(path) = this.path_traverser() {
            path.stop();
        }
    }
}

fn nearest_bug(crab: &EntityAgent) -> Option<Entity> {
    let here = crab.pos().xyz();
    crab.world()
        .get_entities_around(here, SIGHT, 8.0)
        .iter()
        .filter(|other| other.alive())
        .filter(|other| {
            other
                .code()
                .is_some_and(|code| code.to_string().starts_with("game:drifter-"))
        })
        .min_by(|a, b| {
            let distance = |entity: &Entity| entity.pos().xyz().distance_to(here);
            distance(a).total_cmp(&distance(b))
        })
}

// A creature only thinks with a player near, so the test brings one.
#[vsferris::test]
async fn ferris_walks_up_to_a_bug(test: Test) {
    let _player = test.join("Rustacean").await;
    let world = test.api().world();
    let at = test.origin().center();
    let crab = world
        .spawn_creature("ferris:crab", at + Vec3d::new(2.0, 0.0, 0.0))
        .expect("a crab");
    let bug = world
        .spawn_creature("game:drifter-normal", at + Vec3d::new(9.0, 0.0, 0.0))
        .expect("a drifter");
    let apart = || crab.pos().xyz().distance_to(bug.pos().xyz());
    assert!(apart() > 5.0);
    test.until(|| apart() < 2.5).await;
}
