// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::num::NonZeroU32;
use std::ops::Deref;

use super::{rt_import, str_parts, string};

/// A reference to a C# object. Every wrapper type derefs down to this one.
///
/// Holding it keeps the object alive; dropping it lets the garbage collector have it again.
pub struct Object {
    handle: NonZeroU32,
    // Handles belong to the one instance that runs the mod; they are not for other threads.
    local: PhantomData<*const ()>,
}

impl Object {
    /// Takes ownership of a handle the host gave out. Zero is C#'s `null`.
    #[doc(hidden)]
    #[inline]
    pub fn from_raw(handle: u32) -> Option<Self> {
        NonZeroU32::new(handle).map(|handle| Self {
            handle,
            local: PhantomData,
        })
    }

    #[inline]
    pub(crate) fn handle(&self) -> u32 {
        self.handle.get()
    }

    /// Gives the handle up to the host.
    #[inline]
    pub(crate) fn release(self) -> u32 {
        ManuallyDrop::new(self).handle.get()
    }

    /// Whether the C# object is of this type, like `is` in C#.
    pub fn is<T: ObjectType>(&self) -> bool {
        let host = rt_import!("is", fn(object: u32, name: u32, length: u32) -> i32);
        let name = str_parts(T::CS_NAME);
        unsafe { host(self.handle(), name.0, name.1) != 0 }
    }

    /// The same object as a more specific type, or `None` if it is not one, like `as` in C#.
    pub fn cast<T: ObjectType>(&self) -> Option<T> {
        self.is::<T>()
            .then(|| T::from_object(ObjectType::as_object(self).clone()))
    }

    /// The same object as a type it is statically known to have.
    pub fn upcast<T: ObjectType>(&self) -> T
    where
        Self: Is<T>,
    {
        T::from_object(self.clone())
    }

    /// The C# type of this object.
    pub fn cs_type(&self) -> Type {
        let host = rt_import!("type_of", fn(object: u32) -> u32);
        required(unsafe { host(self.handle()) }, "GetType")
    }
}

impl Clone for Object {
    #[inline]
    fn clone(&self) -> Self {
        let host = rt_import!("dup", fn(object: u32) -> u32);
        Self::from_raw(unsafe { host(self.handle()) }).expect("a live handle")
    }
}

impl Drop for Object {
    #[inline]
    fn drop(&mut self) {
        let host = rt_import!("free", fn(object: u32));
        unsafe { host(self.handle()) }
    }
}

impl PartialEq for Object {
    fn eq(&self, other: &Self) -> bool {
        let host = rt_import!("equals", fn(a: u32, b: u32) -> i32);
        unsafe { host(self.handle(), other.handle()) != 0 }
    }
}

impl Eq for Object {}

impl Hash for Object {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let host = rt_import!("hash", fn(object: u32) -> i32);
        unsafe { host(self.handle()) }.hash(state);
    }
}

/// C#'s `ToString`.
impl fmt::Display for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let host = rt_import!("to_string", fn(object: u32) -> i64);
        f.write_str(&string(unsafe { host(self.handle()) }))
    }
}

impl fmt::Debug for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// A Rust type standing for one C# class, interface or struct.
pub trait ObjectType: Sized {
    /// The C# name, as source code spells it.
    const CS_NAME: &'static str;
    /// Whether the C# type takes type arguments, which `CS_NAME` leaves out.
    #[doc(hidden)]
    const GENERIC: bool = false;
    #[doc(hidden)]
    fn from_object(object: Object) -> Self;
    #[doc(hidden)]
    fn as_object(&self) -> &Object;
    #[doc(hidden)]
    fn into_object(self) -> Object;
}

/// A type C# can be told about by name, as a generic argument: every [`ObjectType`], and every
/// class written in Rust.
pub trait TypeArgument {
    #[doc(hidden)]
    const NAME: &'static str;
}

impl<T: ObjectType> TypeArgument for T {
    const NAME: &'static str = T::CS_NAME;
}

impl Object {
    /// The Rust value behind an object made from a `#[vsferris::class]` of this mod, such as
    /// your behavior on an entity: `Limbs::of(&entity.behavior("limbs")?)`.
    pub fn rust_state<T: crate::rt::RustClass>(&self) -> Option<std::rc::Rc<T>> {
        let host = rt_import!("instance_of", fn(object: u32) -> u32);
        super::callbacks::state(unsafe { host(self.handle()) })
    }
}

impl ObjectType for Object {
    const CS_NAME: &'static str = "object";
    fn from_object(object: Object) -> Self {
        object
    }
    fn as_object(&self) -> &Object {
        self
    }
    fn into_object(self) -> Object {
        self
    }
}

impl Is<Object> for Object {}

/// The C# `System.Type`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Type(pub(crate) Object);

crate::cs_class!(Type, Object, "global::System.Type", []);

/// Says that a `Self` can be used wherever a `T` is wanted.
pub trait Is<T> {}

#[doc(hidden)]
#[inline]
pub fn raw<T: ObjectType>(value: &T) -> u32 {
    value.as_object().handle()
}

#[doc(hidden)]
#[inline]
pub fn raw_option<T: ObjectType>(value: &Option<T>) -> u32 {
    value.as_ref().map_or(0, raw)
}

#[doc(hidden)]
#[inline]
pub fn object<T: ObjectType>(handle: u32) -> Option<T> {
    Object::from_raw(handle).map(T::from_object)
}

#[doc(hidden)]
#[inline]
#[track_caller]
pub fn required<T: ObjectType>(handle: u32, from: &str) -> T {
    match object(handle) {
        Some(value) => value,
        None => panic!("{from} returned null"),
    }
}

/// C#'s `null`, for any argument that accepts an object.
#[derive(Clone, Copy, Debug, Default)]
pub struct Null;

/// C#'s `null`.
pub const null: Null = Null;

/// An object argument on its way to the host, keeping temporaries alive until the call is done.
pub struct ArgValue {
    handle: u32,
    _owned: Option<Object>,
}

impl ArgValue {
    #[doc(hidden)]
    #[inline]
    pub fn raw(&self) -> u32 {
        self.handle
    }

    pub(crate) fn borrowed(handle: u32) -> Self {
        Self {
            handle,
            _owned: None,
        }
    }

    pub(crate) fn owned(object: Object) -> Self {
        Self {
            handle: object.handle(),
            _owned: Some(object),
        }
    }
}

/// Anything that can be passed where C# wants a `T`: a reference to a `T` or to something more
/// specific, an `Option` of one, or [`null`].
pub trait Arg<T> {
    #[doc(hidden)]
    fn arg(self) -> ArgValue;
}

impl<T, X: Is<T> + ObjectType> Arg<T> for &X {
    #[inline]
    fn arg(self) -> ArgValue {
        ArgValue::borrowed(raw(self))
    }
}

impl<T, X: Is<T> + ObjectType> Arg<T> for Option<&X> {
    #[inline]
    fn arg(self) -> ArgValue {
        ArgValue::borrowed(self.map_or(0, raw))
    }
}

impl<T, X: Is<T> + ObjectType> Arg<T> for &Option<X> {
    #[inline]
    fn arg(self) -> ArgValue {
        ArgValue::borrowed(raw_option(self))
    }
}

impl<T> Arg<T> for Null {
    #[inline]
    fn arg(self) -> ArgValue {
        ArgValue::borrowed(0)
    }
}

/// A C# event or delegate subscription. Dropping it leaves the subscription in place.
pub struct Subscription(Object);

impl Subscription {
    #[doc(hidden)]
    pub fn from_raw(handle: u32) -> Self {
        Self(Object::from_raw(handle).expect("the host returns a subscription"))
    }

    /// Unsubscribes.
    pub fn cancel(self) {
        let host = rt_import!("unsubscribe", fn(subscription: u32));
        unsafe { host(self.0.handle()) }
    }
}

/// The C# implementation beneath an override; reach it with `this.base()`.
#[repr(transparent)]
pub struct Base<T>(pub(crate) T);

/// The class a C# class derives from, as far as `base.` calls are concerned.
pub trait HasBase: ObjectType {
    type Parent: ObjectType;
}

impl<T> Base<T> {
    #[doc(hidden)]
    #[inline]
    pub fn of(object: &T) -> &Self {
        // SAFETY: `Base` is a transparent wrapper.
        unsafe { &*(object as *const T as *const Self) }
    }
}

impl<T: HasBase> Deref for Base<T> {
    type Target = Base<T::Parent>;

    #[inline]
    fn deref(&self) -> &Base<T::Parent> {
        // SAFETY: every wrapper is a transparent chain down to the same `Object`.
        unsafe { &*(self as *const Self as *const Base<T::Parent>) }
    }
}
