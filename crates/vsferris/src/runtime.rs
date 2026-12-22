//! Keeps the mod's state and routes host events to handlers.
//!
//! A handler can cause an event synchronously (spawning an entity from a spawn handler, say).
//! The state is then already borrowed, so such events are queued and run once it is free.

use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::VecDeque;
use std::rc::Rc;

use log::{Level, LevelFilter, Log, Metadata, Record};
use vsferris_abi::{Op, Reader, Writer};

use crate::host;
use crate::system::{ModSystem, Side};

/// Most events that may be queued behind one dispatch before we assume a feedback loop.
const DRAIN_LIMIT: usize = 10_000;

type Handler = Rc<dyn Fn(&mut Reader<'_>) -> Option<Vec<u8>>>;

thread_local! {
    static HANDLERS: RefCell<Vec<Option<Handler>>> = const { RefCell::new(Vec::new()) };
    static PENDING: RefCell<VecDeque<(u32, Vec<u8>)>> = const { RefCell::new(VecDeque::new()) };
    static HELD: RefCell<Vec<Rc<Cell<bool>>>> = const { RefCell::new(Vec::new()) };
    static LIFECYCLE: RefCell<Option<Lifecycle>> = const { RefCell::new(None) };
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// State that handlers borrow one at a time.
///
/// `RefCell` would not do: a panic aborts without running destructors, so the borrow would
/// never be released. The busy flags are tracked here so the host can clear them.
pub(crate) struct Shared<T> {
    busy: Rc<Cell<bool>>,
    value: UnsafeCell<T>,
}

impl<T> Shared<T> {
    pub(crate) fn new(value: T) -> Rc<Self> {
        Rc::new(Self {
            busy: Rc::new(Cell::new(false)),
            value: UnsafeCell::new(value),
        })
    }

    pub(crate) fn with<R>(&self, run: impl FnOnce(&mut T) -> R) -> Option<R> {
        if self.busy.replace(true) {
            return None;
        }
        HELD.with_borrow_mut(|held| held.push(self.busy.clone()));
        // SAFETY: `busy` was clear, so no other reference to the value exists.
        let result = run(unsafe { &mut *self.value.get() });
        HELD.with_borrow_mut(Vec::pop);
        self.busy.set(false);
        Some(result)
    }
}

pub(crate) fn add_handler(handler: impl Fn(&mut Reader<'_>) -> Option<Vec<u8>> + 'static) -> u32 {
    HANDLERS.with_borrow_mut(|handlers| {
        handlers.push(Some(Rc::new(handler)));
        handlers.len() as u32 - 1
    })
}

pub(crate) fn remove_handler(id: u32) {
    HANDLERS.with_borrow_mut(|handlers| {
        if let Some(slot) = handlers.get_mut(id as usize) {
            *slot = None;
        }
    });
}

fn run_handler(id: u32, payload: &[u8]) -> Option<Vec<u8>> {
    let handler = HANDLERS.with_borrow(|handlers| handlers.get(id as usize).cloned().flatten());
    match handler {
        Some(handler) => handler(&mut Reader::new(payload)),
        None => Some(Vec::new()),
    }
}

fn dispatch(id: u32, payload: Vec<u8>) -> Vec<u8> {
    match run_handler(id, &payload) {
        Some(reply) => reply,
        None => {
            PENDING.with_borrow_mut(|queue| queue.push_back((id, payload)));
            Vec::new()
        }
    }
}

fn drain() {
    if HELD.with_borrow(|held| !held.is_empty()) {
        return;
    }
    for _ in 0..DRAIN_LIMIT {
        let Some((id, payload)) = PENDING.with_borrow_mut(VecDeque::pop_front) else {
            return;
        };
        run_handler(id, &payload);
    }
    PENDING.with_borrow_mut(VecDeque::clear);
    log::error!("dropped queued events: a handler keeps triggering itself");
}

struct Lifecycle {
    assets_loaded: Box<dyn Fn()>,
    start_side: Box<dyn Fn()>,
    dispose: Box<dyn Fn()>,
}

#[doc(hidden)]
pub fn load<M: ModSystem>(side: i32) {
    std::panic::set_hook(Box::new(|info| log::error!("{info}")));
    if log::set_logger(&GameLog).is_ok() {
        log::set_max_level(LevelFilter::Debug);
    }

    let side = if side == 0 {
        Side::Server
    } else {
        Side::Client
    };
    let system = Shared::new(M::default());
    let (assets, started, disposed) = (system.clone(), system.clone(), system.clone());
    LIFECYCLE.set(Some(Lifecycle {
        assets_loaded: Box::new(move || crate::system::assets_loaded(&assets, side)),
        start_side: Box::new(move || crate::system::start_side(&started, side)),
        dispose: Box::new(move || {
            disposed.with(M::dispose);
        }),
    }));
    crate::system::start(&system, side);
}

struct GameLog;

impl Log for GameLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Debug
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            let message = record.args().to_string();
            host::send(
                Op::Log,
                Writer::new().u8(record.level() as u8).str(&message),
            );
        }
    }

    fn flush(&self) {}
}

fn lifecycle(step: impl FnOnce(&Lifecycle)) {
    LIFECYCLE.with_borrow(|lifecycle| {
        if let Some(lifecycle) = lifecycle {
            step(lifecycle);
        }
    });
    drain();
}

#[unsafe(no_mangle)]
extern "C" fn vsferris_fingerprint() -> u32 {
    vsferris_abi::fingerprint()
}

#[unsafe(no_mangle)]
extern "C" fn vsferris_assets_loaded() {
    lifecycle(|l| (l.assets_loaded)());
}

#[unsafe(no_mangle)]
extern "C" fn vsferris_start_side() {
    lifecycle(|l| (l.start_side)());
}

#[unsafe(no_mangle)]
extern "C" fn vsferris_dispose() {
    lifecycle(|l| (l.dispose)());
}

/// Returns room for the host to write the next payload into.
#[unsafe(no_mangle)]
extern "C" fn vsferris_input(length: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        input.clear();
        input.resize(length, 0);
        input.as_mut_ptr()
    })
}

/// Runs a handler and returns the reply's address and length, packed into one integer.
#[unsafe(no_mangle)]
extern "C" fn vsferris_dispatch(id: u32) -> u64 {
    let payload = INPUT.take();
    let reply = dispatch(id, payload);
    drain();
    OUTPUT.with_borrow_mut(|output| {
        *output = reply;
        ((output.as_ptr() as u64) << 32) | output.len() as u64
    })
}

#[unsafe(no_mangle)]
extern "C" fn vsferris_mark() -> u32 {
    HELD.with_borrow(|held| held.len() as u32)
}

/// Releases whatever a panicking call left borrowed.
#[unsafe(no_mangle)]
extern "C" fn vsferris_recover(mark: u32) {
    HELD.with_borrow_mut(|held| {
        while held.len() > mark as usize {
            if let Some(busy) = held.pop() {
                busy.set(false);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_raised_by_a_handler_run_after_it() {
        let state = Shared::new(Vec::new());
        let inner_state = state.clone();
        let inner = add_handler(move |_| {
            inner_state.with(|log| {
                log.push("inner");
                Vec::new()
            })
        });
        let outer_state = state.clone();
        let outer = add_handler(move |_| {
            outer_state.with(|log| {
                log.push("outer start");
                dispatch(inner, Vec::new());
                log.push("outer end");
                Vec::new()
            })
        });

        dispatch(outer, Vec::new());
        drain();

        assert_eq!(
            state.with(|log| log.clone()),
            Some(vec!["outer start", "outer end", "inner"])
        );
    }

    #[test]
    fn recovering_releases_a_borrow_left_behind() {
        let state = Shared::new(0);
        let mark = vsferris_mark();
        state.busy.set(true);
        HELD.with_borrow_mut(|held| held.push(state.busy.clone()));
        assert!(state.with(|_| ()).is_none());

        vsferris_recover(mark);

        assert!(state.with(|_| ()).is_some());
    }
}
