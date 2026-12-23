// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Calls that start in C#: closures, and the methods of classes written in Rust.

use std::any::{Any, TypeId, type_name};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::{ObjectType, Slot, rt_import, str_parts};

struct Slab<T> {
    items: Vec<Option<T>>,
    free: Vec<usize>,
}

impl<T> Slab<T> {
    const fn new() -> Self {
        Self {
            items: Vec::new(),
            free: Vec::new(),
        }
    }

    fn insert(&mut self, item: T) -> u32 {
        let index = match self.free.pop() {
            Some(index) => {
                self.items[index] = Some(item);
                index
            }
            None => {
                self.items.push(Some(item));
                self.items.len() - 1
            }
        };
        index as u32 + 1
    }

    fn get(&self, id: u32) -> Option<&T> {
        self.items.get((id as usize).checked_sub(1)?)?.as_ref()
    }

    fn remove(&mut self, id: u32) -> Option<T> {
        let index = (id as usize).checked_sub(1)?;
        let item = self.items.get_mut(index)?.take();
        if item.is_some() {
            self.free.push(index);
        }
        item
    }
}

type Instance = Rc<dyn Any>;

// An object of a `#[class]`, with its type beside it so that a call need not ask the object.
struct Held {
    class: TypeId,
    state: Instance,
}

struct Closure {
    run: Rc<dyn Fn(*mut u64)>,
    owner: Option<Instance>,
}

thread_local! {
    static INSTANCES: RefCell<Slab<Held>> = const { RefCell::new(Slab::new()) };
    static CLOSURES: RefCell<Slab<Closure>> = const { RefCell::new(Slab::new()) };
    // The object whose method is running. Whoever set it holds a count of it until it puts the
    // one before back. The host saves and restores this around a call, so that a panic does not
    // leave it pointing at the wrong object.
    static CURRENT: Cell<Option<*const dyn Any>> = const { Cell::new(None) };
}

/// A Rust type that is a C# class; implemented by `#[vsferris::class]`.
pub trait RustClass: 'static {
    const ID: &'static str;

    /// Your value behind one of the game's objects, if it was made from this class:
    /// `Limbs::of(&entity.behavior("limbs")?)`.
    fn of(object: &super::Object) -> Option<Rc<Self>>
    where
        Self: Sized,
    {
        object.rust_state()
    }
}

/// The C# `Type` of a class written in Rust, for the game's registration methods.
pub fn class_of<T: RustClass>() -> super::Type {
    let host = rt_import!("class_type", fn(id: u32, length: u32) -> u32);
    let id = str_parts(T::ID);
    super::required(unsafe { host(id.0, id.1) }, "class_of")
}

#[doc(hidden)]
pub fn create<T: 'static>(state: T) -> u32 {
    INSTANCES.with_borrow_mut(|instances| {
        instances.insert(Held {
            class: TypeId::of::<T>(),
            state: Rc::new(state),
        })
    })
}

#[doc(hidden)]
pub fn instantiate<T: RustClass, B: ObjectType>(state: T, id: &str, slots: &[u64]) -> B {
    let instance = create(state);
    let host = rt_import!(
        "construct",
        fn(id: u32, length: u32, instance: u32, slots: u32) -> u32
    );
    let id = str_parts(id);
    let handle = unsafe { host(id.0, id.1, instance, slots.as_ptr() as usize as u32) };
    super::required(handle, T::ID)
}

// The host releases objects and closures only between calls, never while one runs, so what the
// tables hold stays alive for the length of a call without counting it again.

#[doc(hidden)]
pub fn invoke<T: 'static>(instance: u32, method: impl FnOnce(&T)) {
    let pointer = INSTANCES.with_borrow(|instances| {
        let held = instances.get(instance).expect("the object was released");
        assert!(
            held.class == TypeId::of::<T>(),
            "the object is not a {}",
            type_name::<T>()
        );
        Rc::as_ptr(&held.state)
    });
    let previous = CURRENT.replace(Some(pointer));
    // SAFETY: the object is a `T`, as checked, and the table holds it until the call is over.
    method(unsafe { &*pointer.cast::<T>() });
    CURRENT.set(previous);
}

/// The object whose method is running, with a count of its own.
fn running() -> Option<Instance> {
    let pointer = CURRENT.get()?;
    // SAFETY: the pointer comes from an `Rc` that its frame still holds.
    unsafe {
        Rc::increment_strong_count(pointer);
        Some(Rc::from_raw(pointer))
    }
}

#[doc(hidden)]
pub fn this<T: Slot>(slots: *const u64) -> T {
    // SAFETY: the host writes the object into the first slot when the method asks for it.
    unsafe { T::load(slots) }
}

pub(super) fn state<T: 'static>(instance: u32) -> Option<Rc<T>> {
    INSTANCES
        .with_borrow(|instances| instances.get(instance).map(|held| held.state.clone()))
        .and_then(|state| state.downcast().ok())
}

/// Registers a closure the host can call through a C# delegate.
#[doc(hidden)]
pub fn closure(run: impl Fn(*mut u64) + 'static) -> u32 {
    let owner = running();
    CLOSURES.with_borrow_mut(|closures| {
        closures.insert(Closure {
            run: Rc::new(run),
            owner,
        })
    })
}

pub fn current<M: 'static>() -> Rc<M> {
    match running().and_then(|instance| instance.downcast().ok()) {
        Some(typed) => typed,
        None => panic!(
            "on() must be called from a method or closure of {}",
            type_name::<M>()
        ),
    }
}

/// A method that [`on`] can bind to the current object.
pub trait Handler<M, Arguments, Result> {
    type Closure;
    fn bind(self, object: Rc<M>) -> Self::Closure;
}

macro_rules! handlers {
    ($($argument:ident),*) => {
        impl<M, F, R, $($argument),*> Handler<M, ($($argument,)*), R> for F
        where
            M: 'static,
            F: Fn(&M $(, $argument)*) -> R + 'static,
            R: 'static,
            $($argument: 'static,)*
        {
            type Closure = Box<dyn Fn($($argument),*) -> R>;

            #[allow(non_snake_case)]
            fn bind(self, object: Rc<M>) -> Self::Closure {
                Box::new(move |$($argument: $argument),*| self(&object $(, $argument)*))
            }
        }
    };
}

handlers!();
handlers!(A);
handlers!(A, B);
handlers!(A, B, C);
handlers!(A, B, C, D);
handlers!(A, B, C, D, E);
handlers!(A, B, C, D, E, F2);

/// Turns a method of the current object into a closure, for events and callbacks:
/// `api.event().on_player_connecting(on(Self::greet))`.
pub fn on<M: 'static, Arguments, Result, F: Handler<M, Arguments, Result>>(
    method: F,
) -> F::Closure {
    method.bind(current::<M>())
}

#[unsafe(no_mangle)]
extern "C" fn vsf_closure(id: u32, slots: *mut u64) {
    let (run, owner) = CLOSURES.with_borrow(|closures| {
        let closure = closures.get(id).expect("the closure was released");
        (
            Rc::as_ptr(&closure.run),
            closure.owner.as_ref().map(Rc::as_ptr),
        )
    });
    // SAFETY: as for objects, the table holds the closure until the call is over.
    let run = unsafe { &*run };
    match owner {
        Some(owner) => {
            let previous = CURRENT.replace(Some(owner));
            run(slots);
            CURRENT.set(previous);
        }
        None => run(slots),
    }
}

#[unsafe(no_mangle)]
extern "C" fn vsf_release_closure(id: u32) {
    // Dropped outside the borrow: what it captured may release other things.
    let closure = CLOSURES.with_borrow_mut(|closures| closures.remove(id));
    drop(closure);
}

#[unsafe(no_mangle)]
extern "C" fn vsf_release_instance(id: u32) {
    let instance = INSTANCES.with_borrow_mut(|instances| instances.remove(id));
    drop(instance);
}

#[cfg(target_arch = "wasm32")]
const _: () = assert!(size_of::<Cell<Option<*const dyn Any>>>() <= size_of::<u64>());

/// Where the object whose method is running is noted, for the host to save and restore.
#[unsafe(no_mangle)]
extern "C" fn vsf_current() -> *const Cell<Option<*const dyn Any>> {
    CURRENT.with(std::ptr::from_ref)
}
