# 0016. Rust types derive from C# classes

- Status: accepted, superseded in part by 0034 for registration and handlers
- Date: 2026-12-22
- Supersedes: 0007

## Context

Deep mods are subclasses: AI tasks, entity and block behaviors, items, block entities, GUI dialogs, renderers. Traits written by hand per base class cannot cover them.

## Decision

- `#[vsferris::class(Base)] impl MyType { .. }` makes `MyType` a subclass of any overridable game class. `#[vsferris::implements(IThing)]` adds interfaces.
- Each method taking `&self` overrides the member of the same name. A first argument named `this` receives the C# object; `this.base()` calls the parent implementation.
- A function `new` receives the constructor's arguments; without one the type implements `Default`.
- Methods take `&self`: the game calls back into objects while they are running, so `&mut self` cannot be sound. Fields that change use `Cell` and `RefCell`.
- `on(Self::method)` turns a method into a closure for events and callbacks.
- A class written in Rust can be passed where C# wants a type (`class_of::<T>()`, or as a type argument), and `object.state::<T>()` gets the Rust value back from a game object.

## Consequences

- A mod can do what a C# subclass can, AI and patching included.
- `Cell` and `RefCell` appear in mod code, which ADR 0007 had avoided.
- A class that does not override an abstract member fails when the mod is built, not in the editor.
