// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Changing what existing C# methods do, with Harmony: the last resort when there is nothing to
//! override and no event.
//!
//! # Usage
//!
//! Name a method with [`method`], or a constructor with [`constructor`], then add a `prefix` (returning
//! `false` skips the original), a `postfix`, a `finalizer` or a `transpiler`. Types are named as C#
//! does, with their namespace. A wrong name is reported when the patch is added.
//!
//! A patch stays for as long as the mod is loaded, and costs a little every time the method runs.
//!
//! # Examples
//!
//! ```rust,no_run
//! use vsferris::patch;
//!
//! // Nothing made of glass breaks by itself any more.
//! patch::method("Vintagestory.GameContent.BlockGlassPane", "OnNeighbourBlockChange")
//!     .prefix(|_call| false);
//! ```

use std::marker::PhantomData;

use crate::collections::List;
use crate::rt::{
    Object, ObjectType, Slot, Subscription, closure, object, raw_option, rt_import, str_parts,
};

/// The call being patched.
pub struct PatchCall(Object);

impl PatchCall {
    fn read(&self, index: i32) -> Option<Object> {
        let host = rt_import!("patch_get", fn(call: u32, index: i32) -> u32);
        object(unsafe { host(crate::rt::raw(&self.0), index) })
    }

    fn write(&self, index: i32, value: Option<Object>) {
        let host = rt_import!("patch_set", fn(call: u32, index: i32, value: u32));
        unsafe { host(crate::rt::raw(&self.0), index, raw_option(&value)) }
    }

    /// The object whose method runs; `None` for static methods.
    pub fn instance(&self) -> Option<Object> {
        self.read(-1)
    }

    /// The argument at `index`, counting from zero.
    pub fn argument(&self, index: usize) -> Option<Object> {
        self.read(index as i32)
    }

    /// Replaces the argument at `index`; in a prefix, the method receives the new one.
    pub fn set_argument(&self, index: usize, value: impl Into<Option<Object>>) {
        self.write(index as i32, value.into());
    }

    /// What the method returns. In a prefix this is what a skipped method will return.
    pub fn result(&self) -> Option<Object> {
        self.read(-2)
    }

    /// Replaces what the method returns.
    pub fn set_result(&self, value: impl Into<Option<Object>>) {
        self.write(-2, value.into());
    }

    /// In a finalizer, what the method threw.
    pub fn exception(&self) -> Option<Object> {
        self.read(-3)
    }

    /// In a finalizer, replaces what is thrown; `None` swallows it.
    pub fn set_exception(&self, value: impl Into<Option<Object>>) {
        self.write(-3, value.into());
    }
}

/// A method to patch.
pub struct Method<'a> {
    type_name: &'a str,
    name: &'a str,
    parameters: Option<&'a [&'a str]>,
    borrowed: PhantomData<&'a ()>,
}

/// Names a method by its full C# type name, such as `Vintagestory.API.Common.Block`.
pub fn method<'a>(type_name: &'a str, name: &'a str) -> Method<'a> {
    Method {
        type_name,
        name,
        parameters: None,
        borrowed: PhantomData,
    }
}

/// Names a constructor: the one without parameters, or the one [`Method::with_parameters`] selects.
pub fn constructor(type_name: &str) -> Method<'_> {
    method(type_name, ".ctor")
}

impl<'a> Method<'a> {
    /// Selects one overload by the full names of its parameter types.
    pub fn with_parameters(mut self, parameters: &'a [&'a str]) -> Self {
        self.parameters = Some(parameters);
        self
    }

    fn apply(self, kind: i32, run: impl Fn(*mut u64) + 'static) -> Subscription {
        let host = rt_import!(
            "patch",
            fn(
                type_name: u32,
                type_length: u32,
                name: u32,
                name_length: u32,
                parameters: u32,
                count: u32,
                kind: i32,
                handler: u32,
            ) -> u32
        );
        let type_name = str_parts(self.type_name);
        let name = str_parts(self.name);
        let parameters = crate::rt::optional_strs(self.parameters);
        Subscription::from_raw(unsafe {
            host(
                type_name.0,
                type_name.1,
                name.0,
                name.1,
                parameters.ptr(),
                parameters.len(),
                kind,
                closure(run),
            )
        })
    }

    /// Runs before the method. Returning `false` skips the method.
    pub fn prefix(self, handler: impl Fn(&PatchCall) -> bool + 'static) -> Subscription {
        self.apply(0, move |slots| {
            // SAFETY: the host passes the call in the first slot and reads the answer back.
            unsafe {
                let call = PatchCall(<Object as Slot>::load(slots));
                let proceed = handler(&call);
                proceed.store(slots.add(1));
            }
        })
    }

    /// Runs after the method.
    pub fn postfix(self, handler: impl Fn(&PatchCall) + 'static) -> Subscription {
        self.apply(1, observe(handler))
    }

    /// Runs after the method even if it threw, like a `finally` block.
    pub fn finalizer(self, handler: impl Fn(&PatchCall) + 'static) -> Subscription {
        self.apply(2, observe(handler))
    }

    /// Rewrites the method's IL: the handler edits the list of Harmony's `CodeInstruction`s,
    /// which [`crate::rt::Type::named`] and `construct` make more of. It runs while patching.
    pub fn transpiler(self, handler: impl Fn(&List<Object>) + 'static) -> Subscription {
        self.apply(3, move |slots| {
            // SAFETY: the host passes the call in the first slot.
            let call = PatchCall(unsafe { <Object as Slot>::load(slots) });
            if let Some(code) = call.instance() {
                handler(&List::from_object(code));
            }
        })
    }
}

fn observe(handler: impl Fn(&PatchCall) + 'static) -> impl Fn(*mut u64) + 'static {
    move |slots| {
        // SAFETY: the host passes the call in the first slot.
        let call = PatchCall(unsafe { <Object as Slot>::load(slots) });
        handler(&call);
    }
}
