// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Calls to members that only exist once a type argument is chosen: what the generated code of
//! generic methods and generic types is made of.

use super::{
    ArgValue, Object, OptionSlot, Subscription, closure, object, rt_import, str_array, str_parts,
};
use crate::collections::List;

/// Any value C# can hold: numbers, strings, vectors, enums and game objects. It is what a generic
/// parameter of the game accepts.
pub trait Value: OptionSlot {}

impl<T: OptionSlot> Value for T {}

#[doc(hidden)]
pub fn boxed<T: OptionSlot>(value: &T) -> Object {
    let host = rt_import!("box", fn(code: u32, length: u32, slots: u32) -> u32);
    let code = str_parts(T::CODE);
    let mut slots = [0u64; 5];
    // SAFETY: no value is wider than five slots.
    unsafe { value.lend_value(slots.as_mut_ptr()) };
    let handle = unsafe { host(code.0, code.1, slots.as_ptr() as usize as u32) };
    Object::from_raw(handle).expect("boxing a value")
}

#[doc(hidden)]
pub fn value_arg<T: OptionSlot>(value: &T) -> ArgValue {
    ArgValue::owned(boxed(value))
}

#[doc(hidden)]
pub fn no_value() -> ArgValue {
    ArgValue::borrowed(0)
}

#[doc(hidden)]
pub fn string_arg(value: &str) -> ArgValue {
    value_arg(&value.to_owned())
}

#[doc(hidden)]
pub fn optional_string_arg(value: Option<&str>) -> ArgValue {
    value.map_or_else(no_value, string_arg)
}

#[doc(hidden)]
pub fn out_value(handle: u32) -> Option<Object> {
    Object::from_raw(handle)
}

/// The Rust value in a C# object, or `None` for `null`.
#[doc(hidden)]
pub fn value_of<T: OptionSlot>(value: Option<Object>) -> Option<T> {
    value.and_then(|value| value.unbox::<T>())
}

/// Turns a closure into something C# can make a delegate of.
#[doc(hidden)]
pub fn callback(
    arity: usize,
    run: impl Fn(Vec<Option<Object>>) -> Option<Object> + 'static,
) -> ArgValue {
    let host = rt_import!("callback", fn(closure: u32, arity: u32) -> u32);
    let id = closure(move |slots| {
        // SAFETY: the host writes `arity` handles, which are ours, and reads one back.
        unsafe {
            let arguments = (0..arity)
                .map(|i| Object::from_raw(*slots.add(i) as u32))
                .collect();
            let result = run(arguments);
            *slots.add(arity) = result.map_or(0, |value| u64::from(value.release()));
        }
    });
    let handle = unsafe { host(id, arity as u32) };
    ArgValue::owned(Object::from_raw(handle).expect("a callback"))
}

#[doc(hidden)]
pub fn subscription(value: Option<Object>) -> Subscription {
    Subscription::from_raw(value.expect("a subscription").release())
}

/// The host function behind every late-bound member. Each has an import of its own name, so that
/// a compiled mod says which members it uses.
#[doc(hidden)]
#[macro_export]
macro_rules! invoke_import {
    ($name:literal) => {{
        let host = $crate::import!(
            @"rt",
            $name,
            fn(
                operation: i32,
                type_name: u32,
                type_length: u32,
                member: u32,
                member_length: u32,
                signature: u32,
                signature_length: u32,
                types: u32,
                type_count: u32,
                target: u32,
                values: u32,
                count: u32,
                outs: u32,
            ) -> u32
        );
        move |operation, type_name, type_length, member, member_length, signature, signature_length,
              types, type_count, target, values, count, outs| unsafe {
            host(
                operation, type_name, type_length, member, member_length, signature,
                signature_length, types, type_count, target, values, count, outs,
            )
        }
    }};
}

#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn dynamic(
    host: impl Fn(i32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32) -> u32,
    operation: i32,
    type_name: &'static str,
    member: &'static str,
    signature: &'static str,
    types: &[&'static str],
    target: u32,
    values: &[u32],
    outs: &mut [u32],
) -> Option<Object> {
    let type_name = str_parts(type_name);
    let member = str_parts(member);
    let signature = str_parts(signature);
    let types = str_array(types);
    object(host(
        operation,
        type_name.0,
        type_name.1,
        member.0,
        member.1,
        signature.0,
        signature.1,
        types.ptr(),
        types.len(),
        target,
        values.as_ptr() as usize as u32,
        values.len() as u32,
        outs.as_mut_ptr() as usize as u32,
    ))
}

/// A sequence passed where the game wants an array or a list: a slice, a `Vec`, or a C# [`List`].
/// A `&mut` slice also receives what the game wrote, as a C# array would.
pub trait Items<T: Value> {
    #[doc(hidden)]
    fn lend(&self) -> List<T>;
    #[doc(hidden)]
    fn give_back(&mut self, _list: &List<T>) {}
}

fn copied<T: Value>(values: &[T]) -> List<T> {
    let list = List::new();
    for value in values {
        list.push(value);
    }
    list
}

macro_rules! read_only_items {
    ($($target:ty),+) => {
        $(impl<T: Value> Items<T> for $target {
            fn lend(&self) -> List<T> {
                copied(&self[..])
            }
        })+
    };
}

read_only_items!(&[T], &Vec<T>, Vec<T>);

impl<T: Value, const N: usize> Items<T> for [T; N] {
    fn lend(&self) -> List<T> {
        copied(self)
    }
}

impl<T: Value, const N: usize> Items<T> for &[T; N] {
    fn lend(&self) -> List<T> {
        copied(&self[..])
    }
}

impl Items<String> for &[&str] {
    fn lend(&self) -> List<String> {
        self.iter().map(|text| (*text).to_owned()).collect()
    }
}

impl<T: Value> Items<T> for &mut [T] {
    fn lend(&self) -> List<T> {
        copied(self)
    }
    fn give_back(&mut self, list: &List<T>) {
        for (i, slot) in self.iter_mut().enumerate() {
            if let Some(value) = list.get(i) {
                *slot = value;
            }
        }
    }
}

impl<T: Value, const N: usize> Items<T> for &mut [T; N] {
    fn lend(&self) -> List<T> {
        copied(&self[..])
    }
    fn give_back(&mut self, list: &List<T>) {
        Items::give_back(&mut self.as_mut_slice(), list);
    }
}

impl<T: Value> Items<T> for &mut Vec<T> {
    fn lend(&self) -> List<T> {
        copied(self)
    }
    fn give_back(&mut self, list: &List<T>) {
        Items::give_back(&mut self.as_mut_slice(), list);
    }
}

impl<T: Value> Items<T> for &List<T> {
    fn lend(&self) -> List<T> {
        (*self).clone()
    }
}

impl<T: Value> Items<T> for List<T> {
    fn lend(&self) -> List<T> {
        self.clone()
    }
}
