//! The Rust half of `just bench`: each operation here has a twin of the same name in
//! `csharp/BenchCs.cs`, written against the official API. The C# half asks for one at a time
//! over the event bus and prints both.

use std::cell::Cell;
use std::collections::HashMap;
use std::hint::black_box;
use std::rc::Rc;
use std::time::Instant;

use vsferris::api::common::entities::Entity;
use vsferris::api::datastructures::{ITreeAttribute, SyncedTreeAttribute};
use vsferris::game_content::{EntityBehaviorHealth, RefList};
use vsferris::prelude::*;

#[derive(Default)]
struct Bench;

#[vsferris::class(ModSystem)]
impl Bench {
    fn start_server_side(&self, api: ServerApi) {
        api.event()
            .register_event_bus_listener(|name, _handling, data| {
                let Some(data) = data else { return };
                match name.as_str() {
                    "bench:run" => {
                        if let Some(request) = data.cast::<ITreeAttribute>() {
                            run(&request);
                        }
                    }
                    "bench:listen" => {
                        if let Some(tree) = data.cast::<SyncedTreeAttribute>() {
                            listen(&tree);
                        }
                    }
                    _ => {}
                }
            });
    }
}

fn listen(tree: &SyncedTreeAttribute) {
    let heard = Rc::new(Cell::new(0u32));
    tree.register_modified_listener("bench", move || heard.set(heard.get().wrapping_add(1)));
}

// Never inlined, so that each loop is a method of its own, as each C# lambda is: .NET optimises a
// method as large as the whole of `run` far less.
#[inline(never)]
fn measure(passes: i32, count: u32, work: impl Fn(u32)) -> f64 {
    let mut best = f64::MAX;
    for _ in 0..passes {
        let start = Instant::now();
        work(count);
        best = best.min(start.elapsed().as_nanos() as f64);
    }
    best / f64::from(count)
}

fn run(request: &ITreeAttribute) {
    let name = request.get_string("name");
    let count = request.get_int("count") as u32;
    let passes = request.get_int("passes");
    let api = server_api().expect("the server API");
    let world = api.world();
    let blocks = world.block_accessor();
    let spawn = world.default_spawn_position();
    let spot = spawn.xyz().block_pos().offset(0, 20, 0);
    let around = spawn.xyz();
    let entity: Entity = world
        .entities_around(around, 8.0, 8.0)
        .iter()
        .next()
        .expect("an entity the C# half spawned");

    let short_text = "12345678";
    let long_text = "x".repeat(1000);
    let bytes = vec![0u8; 1024];
    let tree = TreeAttribute::new();
    tree.set_string("short", short_text);
    tree.set_string("long", &long_text);
    tree.set_bytes("bytes", &bytes);

    let ns = match name.as_str() {
        "integer arithmetic on an array" => measure(passes, count, |count| {
            let mut values = vec![0u32; 4096];
            let mut total = 0.0f64;
            for i in 0..count {
                let slot = (i as usize * 31) & 4095;
                values[slot] = values[slot].wrapping_mul(1_664_525).wrapping_add(i);
                total += f64::from(values[slot] >> 8).sqrt();
            }
            black_box(total);
        }),
        "sin and cos" => measure(passes, count, |count| {
            let mut total = 0.0f64;
            for i in 0..count {
                total += (f64::from(i) * 0.001).sin() + (f64::from(i) * 0.002).cos();
            }
            black_box(total);
        }),
        "distance between two points" => measure(passes, count, |count| {
            let mut total = 0.0f64;
            let origin = black_box(Vec3d::new(1.0, 2.0, 3.0));
            for i in 0..count {
                total += (Vec3d::new(f64::from(i), 0.0, f64::from(i)) - origin).length();
            }
            black_box(total);
        }),
        "hash map insert and look up" => measure(passes, count, |count| {
            let mut map = HashMap::new();
            for i in 0..count {
                map.insert(i % 1000, i);
                black_box(map[&((i * 7) % 1000 % (i + 1))]);
            }
        }),
        "the same with a FastMap" => measure(passes, count, |count| {
            let mut map = FastMap::default();
            for i in 0..count {
                map.insert(i % 1000, i);
                black_box(map[&((i * 7) % 1000 % (i + 1))]);
            }
        }),
        "sort, per number" => measure(passes, count, |count| {
            let mut values = vec![0i32; 1000];
            for round in 0..(count / 1000) as i32 {
                for (i, value) in values.iter_mut().enumerate() {
                    *value = (i as i32 * 7919 + round) % 1009;
                }
                values.sort_unstable();
                black_box(values[0]);
            }
        }),
        "build a short string" => measure(passes, count, |count| {
            for i in 0..count {
                black_box(format!("crab {i} of {count}"));
            }
        }),

        "read text, 8 characters" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(tree.get_string("short"));
            }
        }),
        "read text, 1000 characters" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(tree.get_string("long"));
            }
        }),
        "write text, 8 characters" => measure(passes, count, |count| {
            for _ in 0..count {
                tree.set_string("written", short_text);
            }
        }),
        "write text, 1000 characters" => measure(passes, count, |count| {
            for _ in 0..count {
                tree.set_string("written", &long_text);
            }
        }),
        "name of an item stack" => {
            let stack =
                ItemStack::new_with_block(&world.block("game:rock-granite").expect("granite"));
            measure(passes, count, |count| {
                for _ in 0..count {
                    black_box(stack.name());
                }
            })
        }
        "read 1 kB of bytes" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(tree.get_bytes("bytes"));
            }
        }),
        "write 1 kB of bytes" => measure(passes, count, |count| {
            for _ in 0..count {
                tree.set_bytes("written", &bytes);
            }
        }),

        "read a property" => {
            let calendar = world.calendar();
            measure(passes, count, |count| {
                for _ in 0..count {
                    black_box(calendar.hour_of_day());
                }
            })
        }
        "read through two objects" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(entity.pos().x());
            }
        }),
        "get an object" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(world.calendar());
            }
        }),
        "read a position" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(entity.pos().xyz().y);
            }
        }),
        "write a field" => measure(passes, count, |count| {
            let y = entity.pos().y();
            for _ in 0..count {
                entity.pos().set_y(y);
            }
        }),
        "block id at a position" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(blocks.block_id(spot));
            }
        }),
        "block at a position" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(blocks.block_by_pos(spot).block_id());
            }
        }),
        "set a block" => measure(passes, count, |count| {
            for _ in 0..count {
                blocks.set_block(0, spot);
            }
        }),

        "generic method, GetBehavior<T>" => measure(passes, count, |count| {
            for _ in 0..count {
                black_box(entity.behavior_as::<EntityBehaviorHealth>());
            }
        }),
        "method of a generic class" => {
            let numbers = RefList::<i32>::new(4);
            numbers.add(&1);
            measure(passes, count, |count| {
                for _ in 0..count {
                    black_box(numbers.get_at(0));
                }
            })
        }
        "element of a game list" => {
            let names: List<String> = ["a", "b", "c", "d"].into_iter().map(String::from).collect();
            measure(passes, count, |count| {
                for i in 0..count {
                    black_box(names.get((i % 4) as usize));
                }
            })
        }
        "10 entities around a point" => measure(passes, count, |count| {
            for _ in 0..count {
                for found in world.entities_around(around, 8.0, 8.0).iter() {
                    black_box(found.entity_id());
                }
            }
        }),
        "the same, with a filter" => measure(passes, count, |count| {
            for _ in 0..count {
                let alive = world.entities_around_with(around, 8.0, 8.0, |e| e.alive());
                for found in alive.iter() {
                    black_box(found.entity_id());
                }
            }
        }),

        "save a number" => measure(passes, count, |count| {
            for i in 0..count {
                tree.set_int("most", i as i32);
            }
        }),
        "save a list of 10 strings" => {
            let crabs: Vec<String> = (0..10).map(|i| format!("crab number {i}")).collect();
            let attributes = tree.cast::<ITreeAttribute>().expect("a tree");
            measure(passes, count, |count| {
                for _ in 0..count {
                    vsferris::saved::put(&attributes, "names", &crabs);
                }
            })
        }
        other => {
            error!("no twin of {other:?}");
            return;
        }
    };
    request.set_double("ns", ns);
}

#[derive(Default)]
struct BenchCounter {
    ticks: Cell<u32>,
}

#[vsferris::class(EntityBehavior)]
impl BenchCounter {
    fn on_game_tick(&self, _delta_time: f32) {
        self.ticks.set(self.ticks.get().wrapping_add(1));
    }

    fn on_entity_receive_damage(&self, _source: Option<DamageSource>, damage: &mut f32) {
        *damage *= 0.5;
    }

    fn property_name(&self) -> String {
        "bench".to_owned()
    }
}
