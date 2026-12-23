// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Reaching anything by name: private members, other mods, and whatever the bindings leave out.
//!
//! This is slower than the typed bindings and is only checked when it runs.
//!
//! # Examples
//!
//! ```rust,no_run
//! use vsferris::prelude::*;
//!
//! fn peek(world: World) {
//!     // A member of an object, private or not.
//!     let calendar = world.get_dynamic("Calendar");
//!
//!     // A static method of a type the mod only knows by name.
//!     let guid = Type::named("System.Guid")
//!         .and_then(|guid| guid.call_static("NewGuid", &[]));
//! }
//! ```

use crate::rt::{
    Arg, ArgValue, Object, ObjectType, OptionSlot, Type, boxed, object, raw, rt_import, str_parts,
};

macro_rules! boxable {
    ($($type:ty),+) => {
        $(
            impl From<$type> for Object {
                fn from(value: $type) -> Self {
                    boxed(&value)
                }
            }

            impl Arg<Object> for $type {
                fn arg(self) -> ArgValue {
                    ArgValue::owned(Object::from(self))
                }
            }
        )+
    };
}

boxable!(
    bool,
    i8,
    u8,
    i16,
    u16,
    i32,
    u32,
    i64,
    u64,
    f32,
    f64,
    char,
    crate::math::Vec3d,
    crate::math::Vec3f,
    crate::math::Vec3i,
    crate::math::BlockPos
);

impl From<&str> for Object {
    fn from(value: &str) -> Self {
        boxed(&value.to_owned())
    }
}

impl From<String> for Object {
    fn from(value: String) -> Self {
        boxed(&value)
    }
}

impl Arg<Object> for &str {
    fn arg(self) -> ArgValue {
        ArgValue::owned(Object::from(self))
    }
}

impl Arg<Object> for String {
    fn arg(self) -> ArgValue {
        ArgValue::owned(Object::from(self))
    }
}

// The game takes asset locations nearly everywhere a code is wanted.
impl Arg<crate::api::common::AssetLocation> for &str {
    fn arg(self) -> ArgValue {
        let host = rt_import!("asset_location", fn(code: u32, length: u32) -> u32);
        let code = str_parts(self);
        let handle = unsafe { host(code.0, code.1) };
        ArgValue::owned(Object::from_raw(handle).expect("an asset location"))
    }
}

fn arguments(values: &[Object]) -> Vec<u32> {
    values.iter().map(raw).collect()
}

fn member(
    target: u32,
    on_type: u32,
    operation: i32,
    name: &str,
    values: &[Object],
) -> Option<Object> {
    let host = rt_import!(
        "reflect",
        fn(
            target: u32,
            on_type: u32,
            operation: i32,
            name: u32,
            length: u32,
            values: u32,
            count: u32,
        ) -> u32
    );
    let name = str_parts(name);
    let values = arguments(values);
    object(unsafe {
        host(
            target,
            on_type,
            operation,
            name.0,
            name.1,
            values.as_ptr() as usize as u32,
            values.len() as u32,
        )
    })
}

// The host reads the number of type arguments after a backtick, and finds them first among the
// values.
fn generic_member(
    target: u32,
    on_type: u32,
    method: &str,
    types: &[Type],
    values: &[Object],
) -> Option<Object> {
    let name = format!("{method}`{}", types.len());
    let all: Vec<Object> = types
        .iter()
        .map(|t| t.as_object().clone())
        .chain(values.iter().cloned())
        .collect();
    member(target, on_type, 0, &name, &all)
}

impl Object {
    /// Calls a method by name, public or not.
    pub fn call_dynamic(&self, method: &str, values: &[Object]) -> Option<Object> {
        member(raw(self), 0, 0, method, values)
    }

    /// Calls a generic method by name, choosing its type arguments: C#'s
    /// `object.Method<A, B>(values)`.
    pub fn call_generic(&self, method: &str, types: &[Type], values: &[Object]) -> Option<Object> {
        generic_member(raw(self), 0, method, types, values)
    }

    /// Reads a field or property by name, public or not.
    pub fn get_dynamic(&self, name: &str) -> Option<Object> {
        member(raw(self), 0, 1, name, &[])
    }

    /// Writes a field or property by name, public or not.
    pub fn set_dynamic(&self, name: &str, value: &Object) {
        member(raw(self), 0, 2, name, std::slice::from_ref(value));
    }

    /// The Rust value inside a boxed C# value, such as an `int` returned by reflection.
    pub fn unbox<T: OptionSlot>(&self) -> Option<T> {
        let host = rt_import!("unbox", fn(object: u32, code: u32, length: u32, slots: u32));
        let code = str_parts(T::CODE);
        let mut slots = [0u64; 5];
        unsafe {
            host(
                raw(self),
                code.0,
                code.1,
                slots.as_mut_ptr() as usize as u32,
            );
            T::load_option(slots.as_ptr())
        }
    }
}

impl Type {
    /// Finds a type among everything the game has loaded, by its full C# name.
    pub fn named(name: &str) -> Option<Type> {
        let host = rt_import!("find_type", fn(name: u32, length: u32) -> u32);
        let name = str_parts(name);
        object(unsafe { host(name.0, name.1) })
    }

    /// Calls a static method by name, private ones included.
    pub fn call_static(&self, method: &str, values: &[Object]) -> Option<Object> {
        member(0, raw(self), 0, method, values)
    }

    /// Calls a static generic method, with `types` as its type arguments.
    pub fn call_static_generic(
        &self,
        method: &str,
        types: &[Type],
        values: &[Object],
    ) -> Option<Object> {
        generic_member(0, raw(self), method, types, values)
    }

    /// Reads a static field or property by name.
    pub fn get_static(&self, name: &str) -> Option<Object> {
        member(0, raw(self), 1, name, &[])
    }

    /// Writes a static field or property by name.
    pub fn set_static(&self, name: &str, value: &Object) {
        member(0, raw(self), 2, name, std::slice::from_ref(value));
    }

    /// Creates an object, choosing the constructor that fits the arguments.
    pub fn construct(&self, values: &[Object]) -> Option<Object> {
        member(0, raw(self), 3, "", values)
    }

    /// This type with its generic parameters filled in.
    pub fn generic(&self, arguments: &[Type]) -> Option<Type> {
        let values: Vec<Object> = arguments.iter().map(|t| t.as_object().clone()).collect();
        member(0, raw(self), 4, "", &values).map(Type::from_object)
    }
}
