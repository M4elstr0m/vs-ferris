//! Measures what calling between Rust and the game costs, on a real server. Run it with
//! `just bench`; the server stops by itself. The counts are small on purpose: the whole run takes a few seconds of one core.

use std::cell::Cell;
use std::hint::black_box;

use vsferris::game_content::RefList;
use vsferris::prelude::*;

#[derive(Default)]
struct Bench;

#[vsferris::class(ModSystem)]
impl Bench {
    fn start_server_side(&self, api: ServerApi) {
        api.event().register_callback(on(Self::run), 3000);
    }
}

impl Bench {
    fn run(&self, _: f32) {
        let api = server_api().expect("the server API");
        let world = api.world();
        let blocks = world.block_accessor();
        let calendar = world.calendar();
        let spawn = world.default_spawn_position().xyz();

        measure(&world, "rust arithmetic and memory", 2_000_000, |count| {
            black_box(kernel(count));
        });
        measure(&world, "property read", 200_000, |count| {
            for _ in 0..count {
                black_box(calendar.hour_of_day());
            }
        });
        measure(&world, "block id at a position", 200_000, |count| {
            let position = spawn.block_pos();
            for offset in 0..count {
                black_box(blocks.block_id(position.offset(0, (offset % 8) as i32, 0)));
            }
        });
        measure(&world, "object returned and dropped", 100_000, |count| {
            for _ in 0..count {
                black_box(world.calendar());
            }
        });
        measure(&world, "string returned", 100_000, |count| {
            let stone = world.block("game:rock-granite").expect("granite");
            let stack = ItemStack::new_with_block(&stone);
            for _ in 0..count {
                black_box(stack.name());
            }
        });

        measure(&world, "list element read", 100_000, |count| {
            let names: List<String> = ["a", "b", "c", "d"].into_iter().map(String::from).collect();
            for index in 0..count {
                black_box(names.get((index % 4) as usize));
            }
        });
        measure(&world, "method of a generic type", 100_000, |count| {
            let numbers = RefList::<i32>::new(4);
            numbers.add(&1);
            for _ in 0..count {
                black_box(numbers.get_at(0));
            }
        });

        let kind = world
            .entity_type("game:drifter-normal")
            .expect("the drifter type");
        let entity = world.class_registry().create_entity(&kind);
        entity.pos().set_pos_vec3d(spawn);
        world.spawn_entity(&entity);
        let counter = Counter::default().instantiate(Some(entity));
        measure(&world, "game calling a rust override", 100_000, |count| {
            for _ in 0..count {
                counter.on_game_tick(0.05);
            }
        });
        // What `#[derive(Saved)]` does with a field: the game's own attribute, or JSON.
        let tree = TreeAttribute::new();
        let attributes = tree.cast::<ITreeAttribute>().expect("a tree");
        measure(&world, "saved number, as the game's", 100_000, |count| {
            for i in 0..count {
                tree.set_int("most", i as i32);
            }
        });
        measure(&world, "saved number, as JSON", 100_000, |count| {
            for i in 0..count {
                vsferris::saved::put(&attributes, "seen", &i);
            }
        });
        let names: Vec<String> = (0..10).map(|i| format!("crab number {i}")).collect();
        measure(
            &world,
            "saved list of 10 strings, as JSON",
            20_000,
            |count| {
                for _ in 0..count {
                    vsferris::saved::put(&attributes, "names", &names);
                }
            },
        );
        info!("BENCH done");
        api.server().shut_down();
    }
}

// The runtime optimises what has run often, some time after it ran, so one pass says little:
// this times several and reports the fastest.
fn measure(world: &World, name: &str, count: u32, work: impl Fn(u32)) {
    let mut best = i64::MAX;
    for _ in 0..40 {
        let start = world.elapsed_milliseconds();
        work(count);
        best = best.min(world.elapsed_milliseconds() - start);
    }
    let nanoseconds = best as f64 * 1_000_000.0 / f64::from(count);
    info!("BENCH {name}: {nanoseconds:.0} ns each ({count} in {best} ms)");
}

fn kernel(count: u32) -> f64 {
    let mut values = vec![0u32; 4096];
    let mut total = 0.0f64;
    for i in 0..count {
        let slot = (i as usize * 31) & 4095;
        values[slot] = values[slot].wrapping_mul(1_664_525).wrapping_add(i);
        total += f64::from(values[slot] >> 8).sqrt();
    }
    total
}

#[derive(Default)]
struct Counter {
    ticks: Cell<u32>,
}

#[vsferris::class(EntityBehavior)]
impl Counter {
    fn on_game_tick(&self, _delta_time: f32) {
        self.ticks.set(self.ticks.get().wrapping_add(1));
    }
}
