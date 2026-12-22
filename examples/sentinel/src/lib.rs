//! A creature with AI of its own: a sentinel that goes to meet any foe it notices. Spawn it
//! with `/entity spawn sentinel:sentinel 1`.

use std::cell::Cell;

use vsferris::prelude::*;

const SIGHT: f32 = 24.0;
const SPEED: f32 = 0.03;

#[derive(Default)]
struct SentinelMod;

#[vsferris::class(ModSystem)]
impl SentinelMod {
    fn start(&self, _api: ICoreAPI) {
        AiTaskRegistry::register::<KeepWatch>("keepwatch");
    }
}

/// The task the entity's JSON calls `keepwatch`.
#[derive(Default)]
struct KeepWatch {
    until_next_path: Cell<f32>,
}

#[vsferris::class(AiTaskBase)]
impl KeepWatch {
    fn should_execute(&self, this: &AiTaskBase) -> bool {
        this.entity()
            .is_some_and(|entity| nearest_foe(&entity).is_some())
    }

    fn start_execute(&self, this: &AiTaskBase) {
        this.base().start_execute();
        self.until_next_path.set(0.0);
    }

    fn continue_execute(&self, this: &AiTaskBase, delta_time: f32) -> bool {
        let Some(sentinel) = this.entity() else {
            return false;
        };
        let (Some(foe), Some(path)) = (nearest_foe(&sentinel), this.path_traverser()) else {
            return false;
        };
        self.until_next_path
            .set(self.until_next_path.get() - delta_time);
        if self.until_next_path.get() <= 0.0 {
            self.until_next_path.set(1.0);
            path.walk_towards(foe.pos().xyz(), SPEED, 1.5, || {}, || {});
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

fn nearest_foe(sentinel: &EntityAgent) -> Option<Entity> {
    let here = sentinel.pos().xyz();
    sentinel
        .world()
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

#[vsferris::test]
fn a_sentinel_has_our_task_and_notices_foes(api: ICoreServerAPI) {
    let world = api.world();
    let at = world.default_spawn_position().xyz() + Vec3d::new(0.0, 2.0, 0.0);
    let sentinel = world
        .spawn_creature("sentinel:sentinel", at)
        .and_then(|entity| entity.cast::<EntityAgent>())
        .expect("a sentinel");
    let tasks = sentinel
        .get_behavior_as::<EntityBehaviorTaskAI>()
        .and_then(|behavior| behavior.task_manager())
        .expect("its tasks");
    assert!(
        tasks
            .all_tasks()
            .iter()
            .any(|task| task.rust_state::<KeepWatch>().is_some())
    );

    let foe = world
        .spawn_creature("game:drifter-normal", at + Vec3d::new(4.0, 0.0, 0.0))
        .expect("a drifter");
    assert!(nearest_foe(&sentinel).is_some());
    foe.die();
    sentinel.die();
}
