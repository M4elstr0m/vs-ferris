//! A library mod: what it marks `#[vsferris::export]` is what `caller`, a C# mod, and `bridge`, a
//! Rust one, call.

use std::cell::RefCell;

use vsferris::api::common::{AppSide, ItemStack};
use vsferris::prelude::*;

thread_local! {
    static CRABS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// A crab arrived in the pool.
#[vsferris::event]
struct CrabAdded {
    crab_name: String,
    total: i32,
}

#[vsferris::event]
struct PoolEmptied;

#[vsferris::event]
struct Tossed {
    stack: ItemStack,
    depth: Option<i32>,
    note: Option<String>,
    at: BlockPos,
}

/// Puts a crab in the pool & says how many live <there>.
#[vsferris::export]
fn add_crab(name: &str) -> i32 {
    let total = CRABS.with_borrow_mut(|crabs| {
        crabs.push(name.to_owned());
        crabs.len() as i32
    });
    CrabAdded {
        crab_name: name.to_owned(),
        total,
    }
    .fire();
    total
}

#[vsferris::export]
fn toss(stack: ItemStack, depth: Option<i32>) {
    Tossed {
        stack,
        depth,
        note: None,
        at: BlockPos::new(1, 2, 3),
    }
    .fire();
}

#[vsferris::export]
fn crab_names() -> Vec<String> {
    CRABS.with_borrow(Clone::clone)
}

#[vsferris::export]
fn crab_at(place: i32) -> Option<String> {
    let place = usize::try_from(place).ok()?;
    CRABS.with_borrow(|crabs| crabs.get(place).cloned())
}

#[vsferris::export]
fn measure(depths: &[i32], scale: Option<f64>) -> f64 {
    f64::from(depths.iter().sum::<i32>()) * scale.unwrap_or(1.0)
}

#[vsferris::export]
fn deeper(at: BlockPos, by: Option<i32>) -> BlockPos {
    at.offset(0, -by.unwrap_or(1), 0)
}

#[vsferris::export]
fn surface(at: Option<Vec3d>) -> Option<Vec3d> {
    at.map(|at| Vec3d::new(at.x, 0.0, at.z))
}

#[vsferris::export]
fn tide(high: bool, depth: i64, pull: f32) -> Option<i64> {
    high.then(|| depth + pull as i64)
}

#[vsferris::export]
fn other_side(side: AppSide) -> Option<AppSide> {
    (side != AppSide::Universal).then(|| {
        if side == AppSide::Server {
            AppSide::Client
        } else {
            AppSide::Server
        }
    })
}

#[vsferris::export]
fn stack_of(code: &str, count: Option<i32>) -> Result<ItemStack, String> {
    let api = server_api().ok_or("there is no server")?;
    api.world()
        .item_stack(code, count.unwrap_or(1))
        .ok_or_else(|| format!("no item is called {code}"))
}

#[vsferris::export]
fn describe(stack: Option<&ItemStack>, note: Option<&str>) -> String {
    match stack {
        Some(stack) => format!(
            "{} x{}{}",
            stack.code(),
            stack.stacksize(),
            note.unwrap_or_default()
        ),
        None => "nothing".into(),
    }
}

#[vsferris::export]
fn empty_the_pool() {
    CRABS.with_borrow_mut(Vec::clear);
    PoolEmptied.fire();
}

#[vsferris::export]
fn sink() -> Result<(), String> {
    Err("the pool has a leak".into())
}

#[vsferris::export]
fn pinch() -> i32 {
    panic!("a crab pinched")
}
