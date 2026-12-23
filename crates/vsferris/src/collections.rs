// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! C# collections, used in place: changes are seen by the game. Beside them, [`FastMap`] and
//! [`FastSet`] are Rust's own map and set with a cheaper hash.

use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;

use rustc_hash::FxBuildHasher;

use crate::rt::{Arg, ArgValue, Is, Object, ObjectType, OptionSlot, rt_import, str_parts};

const WIDEST: usize = 5;
// How many elements an iterator asks for at once: crossing into the game costs far more than
// one element more. The first request is small, for a loop that stops early.
const FIRST_READ: usize = 2;
const READ: usize = 8;

fn code<T: OptionSlot>() -> (u32, u32) {
    str_parts(T::CODE)
}

fn address(slots: &mut [u64; WIDEST]) -> u32 {
    slots.as_mut_ptr() as usize as u32
}

fn lent<T: OptionSlot>(value: &T) -> [u64; WIDEST] {
    let mut slots = [0; WIDEST];
    // SAFETY: no value is wider than `WIDEST`.
    unsafe { value.lend_value(slots.as_mut_ptr()) };
    slots
}

fn loaded<T: OptionSlot>(slots: &[u64; WIDEST]) -> Option<T> {
    // SAFETY: the host wrote a `T` in the layout its code names.
    unsafe { T::load_option(slots.as_ptr()) }
}

fn length_of(object: &Object) -> usize {
    let host = rt_import!("len", fn(collection: u32) -> i32);
    unsafe { host(object.handle()) as usize }
}

fn empty(object: &Object) {
    let host = rt_import!("clear", fn(collection: u32));
    unsafe { host(object.handle()) }
}

macro_rules! wrapper {
    ($name:ident<$($parameter:ident),+>, $cs:literal) => {
        impl<$($parameter: OptionSlot),+> Deref for $name<$($parameter),+> {
            type Target = Object;
            fn deref(&self) -> &Object {
                &self.0
            }
        }

        impl<$($parameter: OptionSlot),+> Clone for $name<$($parameter),+> {
            fn clone(&self) -> Self {
                Self(self.0.clone(), PhantomData)
            }
        }

        impl<$($parameter: OptionSlot),+> fmt::Debug for $name<$($parameter),+> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl<$($parameter: OptionSlot),+> PartialEq for $name<$($parameter),+> {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        impl<$($parameter: OptionSlot),+> ObjectType for $name<$($parameter),+> {
            const CS_NAME: &'static str = $cs;
            fn from_object(object: Object) -> Self {
                Self(object, PhantomData)
            }
            fn as_object(&self) -> &Object {
                &self.0
            }
            fn into_object(self) -> Object {
                self.0
            }
        }

        impl<$($parameter: OptionSlot),+> Is<$name<$($parameter),+>> for $name<$($parameter),+> {}
        impl<$($parameter: OptionSlot),+> Is<Object> for $name<$($parameter),+> {}
    };
}

// The host builds a collection of exactly these C# types, so that it can be passed on as is.
fn create<T: ObjectType>(kind: i32, key: &'static str, value: &'static str) -> T {
    let host = rt_import!(
        "new_collection",
        fn(kind: i32, key: u32, key_length: u32, value: u32, value_length: u32) -> u32
    );
    let key = str_parts(key);
    let value = str_parts(value);
    let handle = unsafe { host(kind, key.0, key.1, value.0, value.1) };
    crate::rt::required(handle, "new collection")
}

/// A [`HashMap`] with a much cheaper hash, for keys a player cannot choose.
///
/// It has every method of `HashMap`, and is made with `FastMap::default()`. Rust's standard
/// hash is slow on purpose, so that nobody can pick keys that all land in the same place and
/// stall the server. This one gives that protection up: use it for ids, block positions and
/// names your mod or the game's files define, and `HashMap` for text a player can type.
///
/// It stays in the mod. For a dictionary the game shares, use [`Map`].
///
/// # C# equivalent
///
/// ```csharp
/// var hits = new Dictionary<long, int>();
/// ```
///
/// # Examples
///
/// ```no_run
/// use vsferris::prelude::*;
///
/// let mut hits: FastMap<i64, u32> = FastMap::default();
/// *hits.entry(42).or_default() += 1;
/// ```
pub type FastMap<K, V> = HashMap<K, V, FxBuildHasher>;

/// A [`HashSet`] with a much cheaper hash, for values a player cannot choose.
///
/// It has every method of `HashSet`, and is made with `FastSet::default()`. When to use it is
/// as for [`FastMap`]. For a set the game shares, use [`Set`].
///
/// # C# equivalent
///
/// ```csharp
/// var visited = new HashSet<BlockPos>();
/// ```
///
/// # Examples
///
/// ```no_run
/// use vsferris::prelude::*;
///
/// let mut visited: FastSet<BlockPos> = FastSet::default();
/// let new = visited.insert(BlockPos::new(1, 2, 3));
/// ```
pub type FastSet<T> = HashSet<T, FxBuildHasher>;

/// A C# list, array or other sequence.
pub struct List<T>(Object, PhantomData<T>);

wrapper!(List<T>, "global::System.Collections.IEnumerable");

impl<T: OptionSlot> List<T> {
    /// A new, empty list. It becomes the list type the game expects when passed to it.
    pub fn new() -> Self {
        create(0, "", T::TYPE)
    }

    /// The number of elements, `null` ones included.
    pub fn len(&self) -> usize {
        length_of(&self.0)
    }

    /// Whether the list has no elements.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The element at `index`, or `None` if there is none or it is `null`.
    pub fn get(&self, index: usize) -> Option<T> {
        let host = rt_import!(
            "list_get",
            fn(list: u32, index: i32, code: u32, length: u32, slots: u32)
        );
        let code = code::<T>();
        let mut slots = [0; WIDEST];
        unsafe {
            host(
                self.0.handle(),
                i32::try_from(index).ok()?,
                code.0,
                code.1,
                address(&mut slots),
            )
        };
        loaded(&slots)
    }

    fn write(&self, operation: i32, index: i32, value: Option<&T>) -> bool {
        let host = rt_import!(
            "list_write",
            fn(list: u32, operation: i32, index: i32, code: u32, length: u32, slots: u32) -> i32
        );
        let code = code::<T>();
        let mut slots = match value {
            Some(value) => lent(value),
            None => {
                let mut slots = [0; WIDEST];
                // SAFETY: no value is wider than `WIDEST`.
                unsafe { T::store_none(slots.as_mut_ptr()) };
                slots
            }
        };
        unsafe {
            host(
                self.0.handle(),
                operation,
                index,
                code.0,
                code.1,
                address(&mut slots),
            ) != 0
        }
    }

    /// Replaces the element at `index`.
    pub fn set(&self, index: usize, value: &T) {
        self.write(0, index as i32, Some(value));
    }

    /// Empties the slot at `index` without shortening the list.
    pub fn set_null(&self, index: usize) {
        self.write(0, index as i32, None);
    }

    /// Adds a value at the end. An array cannot grow.
    pub fn push(&self, value: &T) {
        self.write(1, -1, Some(value));
    }

    /// Puts a value at `index`, moving the later elements up.
    pub fn insert(&self, index: usize, value: &T) {
        self.write(1, index as i32, Some(value));
    }

    /// Removes the element at `index`, moving the later elements down.
    pub fn remove_at(&self, index: usize) {
        self.write(2, index as i32, None);
    }

    /// Removes the first equal element, if there is one.
    pub fn remove(&self, value: &T) -> bool {
        self.write(3, 0, Some(value))
    }

    /// Whether an equal element is in the list, by C#'s equality.
    pub fn contains(&self, value: &T) -> bool {
        self.write(4, 0, Some(value))
    }

    /// Removes every element.
    pub fn clear(&self) {
        empty(&self.0);
    }

    /// The elements in order, skipping `null` ones.
    ///
    /// They are read a few at a time, so a change made to the list during the loop may not be
    /// seen by it.
    pub fn iter(&self) -> Iter<T, &Self> {
        Iter::new(self)
    }

    fn read(&self, start: usize, ready: &mut [Option<T>]) {
        let host = rt_import!(
            "list_read",
            fn(list: u32, start: i32, count: i32, code: u32, length: u32, slots: u32)
        );
        let code = code::<T>();
        let mut slots = [[0; WIDEST]; READ];
        // SAFETY: the host writes `ready.len()` elements, which is at most `READ`.
        unsafe {
            host(
                self.0.handle(),
                start as i32,
                ready.len() as i32,
                code.0,
                code.1,
                slots.as_mut_ptr() as usize as u32,
            )
        };
        for (item, slots) in ready.iter_mut().zip(&slots) {
            *item = loaded(slots);
        }
    }

    /// A copy of the elements, skipping `null` ones.
    pub fn to_vec(&self) -> Vec<T> {
        self.iter().collect()
    }
}

/// The elements of a [`List`], in order, skipping `null` ones.
pub struct Iter<T, L> {
    list: L,
    index: usize,
    length: usize,
    ready: [Option<T>; READ],
    // Which of `ready` comes next, and how many of them were read.
    next: usize,
    filled: usize,
}

impl<T: OptionSlot, L: Borrow<List<T>>> Iter<T, L> {
    fn new(list: L) -> Self {
        let length = list.borrow().len();
        Self {
            list,
            index: 0,
            length,
            ready: std::array::from_fn(|_| None),
            next: 0,
            filled: 0,
        }
    }
}

impl<T: OptionSlot, L: Borrow<List<T>>> Iterator for Iter<T, L> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        loop {
            while self.next < self.filled {
                self.next += 1;
                if let Some(item) = self.ready[self.next - 1].take() {
                    return Some(item);
                }
            }
            if self.index >= self.length {
                return None;
            }
            let most = if self.index == 0 { FIRST_READ } else { READ };
            self.filled = most.min(self.length - self.index);
            self.next = 0;
            self.list
                .borrow()
                .read(self.index, &mut self.ready[..self.filled]);
            self.index += self.filled;
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.length - self.index + self.filled - self.next))
    }
}

impl<T: OptionSlot> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = Iter<T, Self>;
    fn into_iter(self) -> Self::IntoIter {
        Iter::new(self)
    }
}

impl<'a, T: OptionSlot> IntoIterator for &'a List<T> {
    type Item = T;
    type IntoIter = Iter<T, &'a List<T>>;
    fn into_iter(self) -> Self::IntoIter {
        Iter::new(self)
    }
}

impl<T: OptionSlot> Default for List<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: OptionSlot> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let list = Self::new();
        for item in items {
            list.push(&item);
        }
        list
    }
}

impl<T: OptionSlot> Arg<List<T>> for &[T] {
    fn arg(self) -> ArgValue {
        let list = List::<T>::new();
        for item in self {
            list.push(item);
        }
        ArgValue::owned(list.into_object())
    }
}

impl<T: OptionSlot, const N: usize> Arg<List<T>> for &[T; N] {
    fn arg(self) -> ArgValue {
        Arg::<List<T>>::arg(self.as_slice())
    }
}

impl<T: OptionSlot> Arg<List<T>> for &Vec<T> {
    fn arg(self) -> ArgValue {
        Arg::<List<T>>::arg(self.as_slice())
    }
}

/// A tuple builds a list from things of different types: `(&word, &number)` where a list of
/// argument parsers is wanted.
macro_rules! tuple_lists {
    ($($item:ident),+) => {
        impl<T, $($item),+> Arg<List<T>> for ($(&$item,)+)
        where
            T: OptionSlot + ObjectType,
            $($item: Is<T> + ObjectType,)+
        {
            fn arg(self) -> ArgValue {
                #[allow(non_snake_case)]
                let ($($item,)+) = self;
                let list = List::<T>::new();
                $(list.push(&T::from_object($item.as_object().clone()));)+
                ArgValue::owned(list.into_object())
            }
        }
    };
}

tuple_lists!(A);
tuple_lists!(A, B);
tuple_lists!(A, B, C);
tuple_lists!(A, B, C, D);
tuple_lists!(A, B, C, D, E);
tuple_lists!(A, B, C, D, E, F);
tuple_lists!(A, B, C, D, E, F, G);
tuple_lists!(A, B, C, D, E, F, G, H);

impl<const N: usize> Arg<List<String>> for &[&str; N] {
    fn arg(self) -> ArgValue {
        let list: List<String> = self.iter().map(|text| (*text).to_owned()).collect();
        ArgValue::owned(list.into_object())
    }
}

/// A C# dictionary.
pub struct Map<K, V>(Object, PhantomData<(K, V)>);

wrapper!(Map<K, V>, "global::System.Collections.IDictionary");

impl<K: OptionSlot, V: OptionSlot> Map<K, V> {
    /// A new, empty dictionary. It becomes the type the game expects when passed to it.
    pub fn new() -> Self {
        create(1, K::TYPE, V::TYPE)
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        length_of(&self.0)
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn entry(&self, operation: i32, key: &K, value: &mut [u64; WIDEST]) -> bool {
        let host = rt_import!(
            "map_entry",
            fn(
                map: u32,
                operation: i32,
                key_code: u32,
                key_length: u32,
                key: u32,
                value_code: u32,
                value_length: u32,
                value: u32,
            ) -> i32
        );
        let key_code = code::<K>();
        let value_code = code::<V>();
        let mut key = lent(key);
        unsafe {
            host(
                self.0.handle(),
                operation,
                key_code.0,
                key_code.1,
                address(&mut key),
                value_code.0,
                value_code.1,
                address(value),
            ) != 0
        }
    }

    /// The value under `key`, or `None` if there is none or it is `null`.
    pub fn get(&self, key: &K) -> Option<V> {
        let mut value = [0; WIDEST];
        if self.entry(0, key, &mut value) {
            loaded(&value)
        } else {
            None
        }
    }

    /// Whether there is an entry under `key`.
    pub fn contains_key(&self, key: &K) -> bool {
        self.entry(1, key, &mut [0; WIDEST])
    }

    /// Sets the value under `key`, replacing any there.
    pub fn insert(&self, key: &K, value: &V) {
        self.entry(2, key, &mut lent(value));
    }

    /// Removes the entry under `key`, returning whether there was one.
    pub fn remove(&self, key: &K) -> bool {
        self.entry(3, key, &mut [0; WIDEST])
    }

    /// Removes every entry.
    pub fn clear(&self) {
        empty(&self.0);
    }

    fn part(&self, values: bool) -> u32 {
        let host = rt_import!("map_part", fn(map: u32, values: i32) -> u32);
        unsafe { host(self.0.handle(), values as i32) }
    }

    /// A copy of the keys.
    pub fn keys(&self) -> List<K> {
        crate::rt::required(self.part(false), "Keys")
    }

    /// A copy of the values.
    pub fn values(&self) -> List<V> {
        crate::rt::required(self.part(true), "Values")
    }

    /// The entries present when called.
    pub fn iter(&self) -> impl Iterator<Item = (K, V)> + '_ {
        let keys = self.keys().to_vec();
        keys.into_iter()
            .filter_map(|key| self.get(&key).map(|value| (key, value)))
    }
}

impl<K: OptionSlot, V: OptionSlot> Default for Map<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: OptionSlot, V: OptionSlot> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(items: I) -> Self {
        let map = Self::new();
        for (key, value) in items {
            map.insert(&key, &value);
        }
        map
    }
}

impl<K: OptionSlot, V: OptionSlot, S> Arg<Map<K, V>> for &std::collections::HashMap<K, V, S> {
    fn arg(self) -> ArgValue {
        let map = Map::<K, V>::new();
        for (key, value) in self {
            map.insert(key, value);
        }
        ArgValue::owned(map.into_object())
    }
}

/// A C# set.
pub struct Set<T>(Object, PhantomData<T>);

wrapper!(Set<T>, "global::System.Collections.IEnumerable");

impl<T: OptionSlot> Set<T> {
    /// A new, empty set. It becomes the type the game expects when passed to it.
    pub fn new() -> Self {
        create(2, "", T::TYPE)
    }

    fn as_list(&self) -> List<T> {
        List::from_object(self.0.clone())
    }

    /// The number of elements.
    pub fn len(&self) -> usize {
        length_of(&self.0)
    }

    /// Whether the set has no elements.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the value is in the set.
    pub fn contains(&self, value: &T) -> bool {
        self.as_list().contains(value)
    }

    /// Adds a value, returning whether it was new.
    pub fn insert(&self, value: &T) -> bool {
        self.as_list().write(5, 0, Some(value))
    }

    /// Removes a value, returning whether it was there.
    pub fn remove(&self, value: &T) -> bool {
        self.as_list().write(3, 0, Some(value))
    }

    /// Removes every element.
    pub fn clear(&self) {
        empty(&self.0);
    }

    /// A copy of the elements.
    pub fn to_vec(&self) -> Vec<T> {
        self.as_list().to_vec()
    }

    /// The elements, from a copy taken when called.
    pub fn iter(&self) -> impl Iterator<Item = T> {
        self.to_vec().into_iter()
    }
}

impl<T: OptionSlot> Default for Set<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: OptionSlot> FromIterator<T> for Set<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let set = Self::new();
        for item in items {
            set.insert(&item);
        }
        set
    }
}

impl<T: OptionSlot> Arg<Set<T>> for &[T] {
    fn arg(self) -> ArgValue {
        let set = Set::<T>::new();
        for item in self {
            set.insert(item);
        }
        ArgValue::owned(set.into_object())
    }
}
