// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The machinery under the generated bindings: object handles, value marshalling, and the way
//! calls travel between the mod and the game.

#[cfg(all(
    feature = "allocator",
    target_arch = "wasm32",
    not(target_feature = "atomics")
))]
mod alloc;
mod callbacks;
mod dynamic;
mod host;
mod native;
mod object;
mod overrides;
mod slot;

pub use callbacks::{
    Handler, RustClass, class_of, closure, create, current, instantiate, invoke, on, this,
};
pub use dynamic::{
    Items, Value, boxed, callback, dynamic, no_value, optional_string_arg, out_value, string_arg,
    subscription, value_arg, value_of,
};
pub use host::{Level, client_api, log, outside_game, server_api};
pub use native::{NativeBuffer, NativePtr};
pub use object::{
    Arg, ArgValue, Base, HasBase, Is, Null, Object, ObjectType, Subscription, Type, TypeArgument,
    null, object, raw, raw_option, required,
};
pub use overrides::Overrides;
pub use slot::{
    ArrayArg, OptionSlot, Primitive, Slot, StrArray, Writable, optional_slice, optional_str,
    optional_strs, slice_parts, str_array, str_parts, string,
};

/// Declares one function the host provides. The build tool writes the C# behind `cs` imports
/// from their names alone.
#[doc(hidden)]
#[macro_export]
macro_rules! import {
    ($name:literal, fn($($parameter:ident: $type:ty),* $(,)?) $(-> $result:ty)?) => {
        $crate::import!(@"cs", $name, fn($($parameter: $type),*) $(-> $result)?)
    };
    (@$module:literal, $name:literal, fn($($parameter:ident: $type:ty),* $(,)?) $(-> $result:ty)?) => {
        // The closure gives each declaration a path of its own: without one, two of them in a
        // single function compile to one, and both calls reach the first import.
        (|| {
            #[cfg(target_arch = "wasm32")]
            #[link(wasm_import_module = $module)]
            unsafe extern "C" {
                #[link_name = $name]
                fn host($($parameter: $type),*) $(-> $result)?;
            }
            #[cfg(not(target_arch = "wasm32"))]
            unsafe fn host($($parameter: $type),*) $(-> $result)? {
                $(let _ = $parameter;)*
                $crate::rt::outside_game()
            }
            host
        })()
    };
}

/// A function of the hand-written host.
macro_rules! rt_import {
    ($name:literal, fn($($parameter:ident: $type:ty),* $(,)?) $(-> $result:ty)?) => {
        $crate::import!(@"rt", $name, fn($($parameter: $type),*) $(-> $result)?)
    };
}
pub(crate) use rt_import;

/// Calls an override with or without the C# object, depending on what it declares.
#[doc(hidden)]
#[macro_export]
macro_rules! __vs_call {
    (with_this, $method:expr, $object:ident, $slots:ident $(, $argument:expr)*) => {
        $method($object, &$crate::rt::this($slots) $(, $argument)*)
    };
    (bare, $method:expr, $object:ident, $slots:ident $(, $argument:expr)*) => {
        $method($object $(, $argument)*)
    };
}

/// The wrapper boilerplate of one C# type.
#[doc(hidden)]
#[macro_export]
macro_rules! cs_class {
    ($name:ident, $parent:ty, $cs:literal, [$($ancestor:ty),*]) => {
        impl ::core::ops::Deref for $name {
            type Target = $parent;
            #[inline]
            fn deref(&self) -> &$parent {
                &self.0
            }
        }
        impl $crate::rt::ObjectType for $name {
            const CS_NAME: &'static str = $cs;
            #[inline]
            fn from_object(object: $crate::rt::Object) -> Self {
                Self(<$parent as $crate::rt::ObjectType>::from_object(object))
            }
            #[inline]
            fn as_object(&self) -> &$crate::rt::Object {
                $crate::rt::ObjectType::as_object(&self.0)
            }
            #[inline]
            fn into_object(self) -> $crate::rt::Object {
                $crate::rt::ObjectType::into_object(self.0)
            }
        }
        impl $name {
            /// Calls the C# implementation that an override replaced, like `base.` in C#.
            #[inline]
            pub fn base(&self) -> &$crate::rt::Base<$name> {
                $crate::rt::Base::of(self)
            }
        }
        impl $crate::rt::Is<$name> for $name {}
        impl $crate::rt::Is<$crate::rt::Object> for $name {}
        $(impl $crate::rt::Is<$ancestor> for $name {})*
    };
}

/// The conversions of one C# enum.
#[doc(hidden)]
#[macro_export]
macro_rules! cs_enum {
    ($name:ident, $repr:ty, $cs:literal, [$(($value:expr, $member:literal)),*]) => {
        impl $crate::exports::Argument for $name {
            const CODE: [&'static str; 4] = ["", "", <$name as $crate::rt::Slot>::CODE, ""];
        }
        impl $crate::exports::Argument for ::core::option::Option<$name> {
            const CODE: [&'static str; 4] = ["?", "", <$name as $crate::rt::Slot>::CODE, ""];
        }
        impl ::core::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                const NAMES: &[($repr, &str)] = &[$(($value, $member)),*];
                $crate::rt::enum_name(f, ::core::stringify!($name), self.0, NAMES)
            }
        }
        impl ::core::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }
        }
        impl ::core::ops::BitAnd for $name {
            type Output = Self;
            fn bitand(self, other: Self) -> Self {
                Self(self.0 & other.0)
            }
        }
        impl $crate::rt::OptionSlot for $name {
            const WIDTH: usize = 2;
            const CODE: &'static str = ::core::concat!("e{", $cs, "}");
            const TYPE: &'static str = $cs;
            unsafe fn load_option(slots: *const u64) -> Option<Self> {
                unsafe { (*slots != 0).then(|| Self(*slots.add(1) as $repr)) }
            }
            unsafe fn lend_value(&self, slots: *mut u64) {
                unsafe {
                    *slots = 1;
                    *slots.add(1) = self.0 as u64;
                }
            }
            unsafe fn store_value(self, slots: *mut u64) {
                unsafe { $crate::rt::OptionSlot::lend_value(&self, slots) }
            }
            unsafe fn store_none(slots: *mut u64) {
                unsafe { *slots = 0 }
            }
        }
        impl $crate::rt::Slot for $name {
            const CODE: &'static str = ::core::concat!("e{", $cs, "}");
            unsafe fn load(slots: *const u64) -> Self {
                Self(unsafe { *slots } as $repr)
            }
            unsafe fn lend(&self, slots: *mut u64) {
                unsafe { *slots = self.0 as u64 }
            }
            unsafe fn store(self, slots: *mut u64) {
                unsafe { *slots = self.0 as u64 }
            }
        }
    };
}

/// The wrapper boilerplate of one generic C# type.
#[doc(hidden)]
#[macro_export]
macro_rules! cs_generic {
    ($name:ident<$($parameter:ident),+>, $parent:ty, $cs:literal, [$($ancestor:ty),*]) => {
        impl<$($parameter: $crate::rt::Value),+> ::core::ops::Deref for $name<$($parameter),+> {
            type Target = $parent;
            #[inline]
            fn deref(&self) -> &$parent {
                &self.0
            }
        }
        impl<$($parameter: $crate::rt::Value),+> $crate::rt::ObjectType for $name<$($parameter),+> {
            const CS_NAME: &'static str = $cs;
            const GENERIC: bool = true;
            fn from_object(object: $crate::rt::Object) -> Self {
                Self(
                    <$parent as $crate::rt::ObjectType>::from_object(object),
                    ::core::marker::PhantomData,
                )
            }
            fn as_object(&self) -> &$crate::rt::Object {
                $crate::rt::ObjectType::as_object(&self.0)
            }
            fn into_object(self) -> $crate::rt::Object {
                $crate::rt::ObjectType::into_object(self.0)
            }
        }
        impl<$($parameter: $crate::rt::Value),+> ::core::convert::From<$crate::rt::Object>
            for $name<$($parameter),+>
        {
            fn from(object: $crate::rt::Object) -> Self {
                $crate::rt::ObjectType::from_object(object)
            }
        }
        impl<$($parameter: $crate::rt::Value),+> ::core::clone::Clone for $name<$($parameter),+> {
            fn clone(&self) -> Self {
                Self(::core::clone::Clone::clone(&self.0), ::core::marker::PhantomData)
            }
        }
        impl<$($parameter: $crate::rt::Value),+> ::core::fmt::Debug for $name<$($parameter),+> {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                ::core::fmt::Debug::fmt(&self.0, f)
            }
        }
        impl<$($parameter: $crate::rt::Value),+> $crate::rt::Is<$name<$($parameter),+>>
            for $name<$($parameter),+> {}
        impl<$($parameter: $crate::rt::Value),+> $crate::rt::Is<$crate::rt::Object>
            for $name<$($parameter),+> {}
        $(impl<T: $crate::rt::Value> $crate::rt::Is<$ancestor> for $name<T> {})*
    };
}

/// An enum value by its name, flags by all of theirs, anything else by its number.
#[doc(hidden)]
pub fn enum_name<T: Copy + Into<i64>>(
    f: &mut std::fmt::Formatter<'_>,
    of: &str,
    value: T,
    names: &[(T, &str)],
) -> std::fmt::Result {
    let value = value.into();
    if let Some((_, name)) = names.iter().find(|(known, _)| (*known).into() == value) {
        return write!(f, "{of}::{name}");
    }
    let mut left = value;
    let mut flags = Vec::new();
    for (known, name) in names.iter().rev() {
        let known = (*known).into();
        if known != 0 && left & known == known {
            left &= !known;
            flags.push(*name);
        }
    }
    if left == 0 && !flags.is_empty() {
        flags.reverse();
        write!(f, "{of}({})", flags.join(" | "))
    } else {
        write!(f, "{of}({value})")
    }
}
