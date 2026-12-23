// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Calls that start in C#: closures, and the methods of classes written in Rust.

use std::any::{Any, type_name};
use std::cell::RefCell;
use std::rc::Rc;

use super::{ObjectType, Slot, rt_import, str_parts};

struct Slab<T> {
    items: Vec<Option<T>>,
    free: Vec<usize>,
}

impl<T: Clone> Slab<T> {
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

    fn get(&self, id: u32) -> Option<T> {
        self.items.get((id as usize).checked_sub(1)?)?.clone()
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

#[derive(Clone)]
struct Closure {
    run: Rc<dyn Fn(*mut u64)>,
    owner: Option<Instance>,
}

thread_local! {
    static INSTANCES: RefCell<Slab<Instance>> = const { RefCell::new(Slab::new()) };
    static CLOSURES: RefCell<Slab<Closure>> = const { RefCell::new(Slab::new()) };
    // The objects whose methods are running, innermost last.
    static CURRENT: RefCell<Vec<Instance>> = const { RefCell::new(Vec::new()) };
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
    INSTANCES.with_borrow_mut(|instances| instances.insert(Rc::new(state)))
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

#[doc(hidden)]
pub fn invoke<T: 'static>(instance: u32, method: impl FnOnce(&T)) {
    let state = INSTANCES
        .with_borrow(|instances| instances.get(instance))
        .expect("the object was released");
    CURRENT.with_borrow_mut(|current| current.push(state.clone()));
    match state.downcast_ref::<T>() {
        Some(typed) => method(typed),
        None => panic!("the object is not a {}", type_name::<T>()),
    }
    CURRENT.with_borrow_mut(Vec::pop);
}

#[doc(hidden)]
pub fn this<T: Slot>(slots: *const u64) -> T {
    // SAFETY: the host writes the object into the first slot when the method asks for it.
    unsafe { T::load(slots) }
}

pub(super) fn state<T: 'static>(instance: u32) -> Option<Rc<T>> {
    INSTANCES
        .with_borrow(|instances| instances.get(instance))
        .and_then(|state| state.downcast().ok())
}

/// Registers a closure the host can call through a C# delegate.
#[doc(hidden)]
pub fn closure(run: impl Fn(*mut u64) + 'static) -> u32 {
    let owner = CURRENT.with_borrow(|current| current.last().cloned());
    CLOSURES.with_borrow_mut(|closures| {
        closures.insert(Closure {
            run: Rc::new(run),
            owner,
        })
    })
}

pub fn current<M: 'static>() -> Rc<M> {
    let instance = CURRENT.with_borrow(|current| current.last().cloned());
    match instance.and_then(|instance| instance.downcast().ok()) {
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
    let closure = CLOSURES
        .with_borrow(|closures| closures.get(id))
        .expect("the closure was released");
    let owned = closure.owner.is_some();
    if let Some(owner) = closure.owner {
        CURRENT.with_borrow_mut(|current| current.push(owner));
    }
    (closure.run)(slots);
    if owned {
        CURRENT.with_borrow_mut(Vec::pop);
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

#[unsafe(no_mangle)]
extern "C" fn vsf_mark() -> u32 {
    CURRENT.with_borrow(|current| current.len() as u32)
}

/// Forgets the calls a panic left unfinished.
#[unsafe(no_mangle)]
extern "C" fn vsf_recover(mark: u32) {
    while CURRENT.with_borrow(|current| current.len() as u32) > mark {
        let instance = CURRENT.with_borrow_mut(Vec::pop);
        drop(instance);
    }
}
