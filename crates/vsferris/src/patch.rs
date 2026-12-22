//! Changing what existing C# methods do, with Harmony: the last resort when there is nothing to
//! override and no event.

use std::marker::PhantomData;

use crate::rt::{Object, Slot, Subscription, closure, object, raw_option, rt_import, str_parts};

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

    pub fn set_argument(&self, index: usize, value: impl Into<Option<Object>>) {
        self.write(index as i32, value.into());
    }

    /// What the method returns. In a prefix this is what a skipped method will return.
    pub fn result(&self) -> Option<Object> {
        self.read(-2)
    }

    pub fn set_result(&self, value: impl Into<Option<Object>>) {
        self.write(-2, value.into());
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

    fn apply(self, postfix: bool, run: impl Fn(*mut u64) + 'static) -> Subscription {
        let host = rt_import!(
            "patch",
            fn(
                type_name: u32,
                type_length: u32,
                name: u32,
                name_length: u32,
                parameters: u32,
                count: u32,
                postfix: i32,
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
                postfix as i32,
                closure(run),
            )
        })
    }

    /// Runs before the method. Returning `false` skips the method.
    pub fn prefix(self, handler: impl Fn(&PatchCall) -> bool + 'static) -> Subscription {
        self.apply(false, move |slots| {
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
        self.apply(true, move |slots| {
            // SAFETY: as above.
            let call = PatchCall(unsafe { <Object as Slot>::load(slots) });
            handler(&call);
        })
    }
}
