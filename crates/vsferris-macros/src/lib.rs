// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The attributes of `vsferris`; use them through that crate.

mod call;
mod class;
mod data;
mod editor;
mod exports;
mod hooks;
mod relaxed;
mod screen;
mod text;

use proc_macro::TokenStream;
use quote::quote;
use syn::{Item, ItemFn, ItemImpl, ItemStruct, Path, parse_macro_input};

use hooks::Kind;

/// Makes a Rust type a subclass of a C# class: `#[class(Block)] impl Lantern { ... }`.
///
/// # What goes in the parentheses
///
/// The game class yours is a kind of. In an editor, type a letter to complete it, and **hover the
/// name to see every method you can write** and when the game calls each. The usual ones:
///
/// | Base | For |
/// |---|---|
/// | `ModSystem` | code that runs when the mod loads, on the server, the client or both |
/// | `Block`, `BlockBehavior` | what a block does |
/// | `BlockEntity`, `BlockEntityBehavior` | a block with state of its own |
/// | `Item`, `CollectibleBehavior` | what an item does in the hand |
/// | `Entity`, `EntityBehavior` | creatures, and what they do as time passes |
/// | `AiTaskBase` | something a creature decides to do |
/// | `GuiDialog`, `HudElement` | windows and what stays on screen |
///
/// From a terminal, `vsferris api ModSystem` shows the same.
///
/// ```ignore
/// #[derive(Default)]
/// struct Radio;
///
/// #[vsferris::class(ModSystem)]
/// impl Radio {
///     fn start_client_side(&self, api: ClientApi) {}
/// }
/// ```
///
/// # What goes in the block
///
/// A method that takes `&self` and has the name of a C# member overrides it. Declare
/// `this: &Block` as the first argument to receive the C# object, or leave it out. A function
/// named `new` receives the arguments of the C# constructor; without one the type must implement
/// `Default`. A method of the mod's own is marked `#[helper]`, or goes in a plain `impl` block:
/// any other name is an error.
///
/// In an editor, type `fn` and the start of a name: the methods of the base are offered, and the
/// one accepted is written with its parameters.
///
/// An override takes the parameters it uses, by the names the game gives them, or all of them in
/// order under any names. A type that overrides nothing can carry the attribute itself:
/// `#[class(BlockEntity)] struct Counter { ... }`. Overrides are only found in an `impl` block that
/// has the attribute.
///
/// Blocks, items, entities, block entities, behaviors and AI tasks are registered with the game
/// under the type's name, or under what `#[class(Block, name = "Lantern")]` says.
///
/// Methods of a `ModSystem` can also be marked [`macro@on`], [`macro@command`],
/// [`macro@on_message`] and [`macro@every`]; those of a `BlockEntity`, [`macro@every`].
#[proc_macro_attribute]
pub fn class(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let arguments = parse_macro_input!(arguments as class::Arguments);
    let base = match arguments.base {
        Some(path) => class::last_segment(path),
        None => quote::format_ident!("Object"),
    };
    // Made from the tokens, so that it is there while the block does not parse.
    let offered = editor::offer(&base, &item.clone().into());
    let expanded = match syn::parse::<Item>(item) {
        Ok(Item::Impl(block)) => class::expand(block, &base, true, arguments.name),
        Ok(Item::Struct(item)) => class::declare(&item, &base, arguments.name),
        Ok(other) => syn::Error::new_spanned(other, "expected `impl Type` or `struct Type`")
            .to_compile_error(),
        Err(error) => error.to_compile_error(),
    };
    quote::quote!(#offered #expanded).into()
}

/// Implements a C# interface: `#[implements(Renderer)] impl Outline { ... }`.
///
/// The type also needs `#[class]` or `#[class(SomeBase)]` on one of its `impl` blocks. In an
/// editor, type a letter inside the parentheses to complete the interface, and hover its name to
/// see the methods to write. `Renderer`, which draws every frame, is one.
#[proc_macro_attribute]
pub fn implements(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let interface = class::last_segment(parse_macro_input!(arguments as Path));
    let offered = editor::offer(&interface, &item.clone().into());
    let expanded = match syn::parse::<ItemImpl>(item) {
        Ok(block) => class::expand(block, &interface, false, None),
        Err(error) => error.to_compile_error(),
    };
    quote::quote!(#offered #expanded).into()
}

fn hook(kind: Kind, arguments: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as ItemFn);
    match hooks::free(kind, arguments.into(), &function) {
        Ok(shim) => quote! { #function #shim }.into(),
        Err(error) => {
            let error = error.to_compile_error();
            quote! { #function #error }.into()
        }
    }
}

/// Calls a function when something happens in the game.
///
/// On a free function, or on a method of a `ModSystem`, both without any registration:
///
/// ```ignore
/// #[vsferris::on(player_loaded)]
/// fn greet(player: ServerPlayer) {
///     player.tell("Welcome");
/// }
/// ```
///
/// # What goes in the parentheses
///
/// An event of `api.event()`, without its `on_`: the server's, or the client's when written
/// `client::name`. In an editor, type a letter to complete it, and hover a name to see when it
/// happens and what your function receives. Often used:
///
/// - `player_loaded`, `player_ready`: a player is in the world
/// - `block_placed`, `block_broken`: a player changed a block
/// - `entity_death`, `save_game_loaded`
/// - `client::level_finalize`: the client's world is ready
/// - `client::key_down`, `client::mouse_down`
#[proc_macro_attribute]
pub fn on(arguments: TokenStream, item: TokenStream) -> TokenStream {
    hook(Kind::Event, arguments, item)
}

/// Calls a function again and again on the server: `#[every(500ms)]` or `#[every(2s)]`.
///
/// The function takes nothing; as a method, `&self` and, if wanted, `this`.
///
/// On a free function, a method of a `ModSystem`, or a method of a `BlockEntity`, which then runs
/// for as long as that block entity is loaded.
#[proc_macro_attribute]
pub fn every(arguments: TokenStream, item: TokenStream) -> TokenStream {
    hook(Kind::Every, arguments, item)
}

/// A chat command, on a free function or a method of a `ModSystem`.
///
/// ```ignore
/// #[vsferris::command("give-conch", "give-conch-cmd-desc", privilege = "give")]
/// fn conches(caller: ServerPlayer, count: Option<i32>) -> String {
///     format!("{} conches for {}", count.unwrap_or(1), caller.name())
/// }
/// ```
///
/// The parameters are what the player types: `String` for a word (all that is left when named
/// `rest`), `i32`, `i64`, `f32`, `f64`, `bool`, or an `Option` of one for an argument that may be
/// left out. A `ServerPlayer` is whoever typed the command, a `TextCommandCallingArgs` the whole
/// call. It answers with a `String`, a `Result<String, String>`, a `TextCommandResult` or
/// nothing. The privilege is `chat` unless said otherwise.
///
/// The description is a key of `assets/<modid>/lang/en.json`, never the text itself, and a key
/// that is not there is a compile error.
#[proc_macro_attribute]
pub fn command(arguments: TokenStream, item: TokenStream) -> TokenStream {
    hook(Kind::Command, arguments, item)
}

/// Calls a function when a [`macro@message`] arrives, on a free function or a method of a
/// `ModSystem`. With `(player: ServerPlayer, message: T)` it handles what clients send the server;
/// with `(message: T)`, what the server sends a client.
#[proc_macro_attribute]
pub fn on_message(arguments: TokenStream, item: TokenStream) -> TokenStream {
    hook(Kind::Message, arguments, item)
}

/// A function other mods can call, C# ones included: it becomes a `public static` method of the
/// built mod.
///
/// ```ignore
/// /// How many crabs live here.
/// #[vsferris::export]
/// fn crabs_near(position: BlockPos, radius: i32) -> i32 {
///     // ..
/// }
/// ```
///
/// From C#, in a mod whose id is `rockpool`:
/// `VsFerris.rockpool.RockpoolApi.CrabsNear(pos, 8)`. The `vsferris::exports` module says which
/// types cross and how a caller sees an error.
#[proc_macro_attribute]
pub fn export(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as ItemFn);
    match exports::expand(arguments.into(), &function) {
        Ok(export) => quote! { #function #export }.into(),
        Err(error) => {
            let error = error.to_compile_error();
            quote! { #function #error }.into()
        }
    }
}

/// Something the mod announces and other mods subscribe to: a C# `event` of the built mod. Fire it
/// with `fire()`.
///
/// ```ignore
/// /// A crab arrived.
/// #[vsferris::event]
/// struct CrabAdded {
///     name: String,
///     total: i32,
/// }
///
/// CrabAdded { name, total }.fire();
/// ```
///
/// From C#, in a mod whose id is `rockpool`:
/// `VsFerris.rockpool.RockpoolApi.CrabAdded += (name, total) => ..;`. The fields may hold what an
/// exported function takes: see the `vsferris::exports` module. Subscribers only listen.
///
/// For the mod's own code to hear of something, call a function: this is for other mods.
#[proc_macro_attribute]
pub fn event(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as ItemStruct);
    match exports::event(arguments.into(), &item) {
        Ok(event) => quote! { #item #event }.into(),
        Err(error) => {
            let error = error.to_compile_error();
            quote! { #item #error }.into()
        }
    }
}

/// A struct that travels between server and clients, on a channel of its own.
///
/// ```ignore
/// #[vsferris::message]
/// struct Tally {
///     squashed: u32,
/// }
///
/// Tally { squashed: 3 }.send_to(&player);
/// ```
///
/// It gets `send_to(&player)` and `broadcast()` for the server, and `send_to_server()` for the
/// client. Receive it with [`macro@on_message`].
#[proc_macro_attribute]
pub fn message(_arguments: TokenStream, item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as ItemStruct);
    data::message(&item)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// A dialog of the client's, shown with what its `view` returns.
///
/// ```ignore
/// #[derive(Default)]
/// struct Tracker {
///     squashed: Cell<u32>,
/// }
///
/// #[vsferris::screen(key = J, name = "mymod:hotkey")]
/// impl Tracker {
///     fn view(&self) -> Panel {
///         Panel::new()
///             .title("Tracker")
///             .text(t!("squashed", self.squashed.get()))
///             .button("Close", Self::close)
///     }
/// }
/// ```
///
/// # What goes in the parentheses
///
/// `key` is the hot key that opens and closes it, such as `J`, and `name` what the controls
/// settings call that key. Both may be left out.
///
/// # What goes in the block
///
/// - `fn view(&self) -> Panel`, required: what the dialog shows. A `Panel` is made of `title`,
///   `text` and `button`, and `width` sets how wide it is
/// - `fn opened(&self)` and `fn closed(&self)`, when something should happen then
/// - any other method of your own
///
/// The type is `Default`, and gets `open()`, `close()`, `toggle()` and `is_open()`.
#[proc_macro_attribute]
pub fn screen(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let arguments = parse_macro_input!(arguments as screen::Arguments);
    let block = parse_macro_input!(item as ItemImpl);
    screen::expand(arguments, block)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// Keeps the `Cell` and `RefCell` fields of a `BlockEntity`, an `EntityBehavior` or a
/// `ModSystem` in the save, each under its own name. `#[saved(skip)]` leaves a field out.
#[proc_macro_derive(Saved, attributes(saved))]
pub fn saved(item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as ItemStruct);
    data::saved(&item)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

#[doc(hidden)]
#[proc_macro]
pub fn __override_call(input: TokenStream) -> TokenStream {
    call::expand(input.into())
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// A text of the mod's language files, with its arguments: `t!("greeting", player.name())`.
///
/// A key without a domain is the mod's own, and is looked up in `assets/<modid>/lang/en.json`
/// while compiling: a key that is not there, or a text that takes more arguments than are given,
/// is an error.
#[proc_macro]
pub fn t(input: TokenStream) -> TokenStream {
    data::translate(input.into())
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// Marks a function to run inside the game by `vsferris test`: a headless server loads the mod,
/// runs each test once the world is up and reports which passed. A test fails by panicking, as
/// with `assert!`, by returning an `Err`, when a call into the game throws outside `try_call`, or
/// by taking longer than its time limit: 30 seconds, or what `timeout = 60` says.
///
/// The function takes nothing, a `ServerApi` or a `vsferris::testing::Test`, and may be
/// `async`. The server keeps ticking while it waits, and `Test::join` brings in players: see the
/// `vsferris::testing` module. It is left out of the mods you ship.
///
/// # What a test can do
///
/// - `test.join(name)`, `test.api()`, `test.origin()`, `test.wait(..)`, `test.ticks(..)`,
///   `test.until(..)`
/// - a player: `say`, `hears`, `heard`, `hold`, `select_slot`, `use_item`, `use_item_on`,
///   `use_block`, `place_block`, `break_block`, `attack`, `interact`, `move_to`, `send`,
///   `receive`, `respawn`, `leave`
///
/// ```ignore
/// #[vsferris::test]
/// async fn a_player_can_hold_a_conch(test: Test) {
///     let ferris = test.join("Ferris").await;
///     let conch = test.api().world().item_stack("conch:conch", 1);
///     ferris.hold(&conch.expect("the conch"));
///     ferris.use_item().await;
/// }
/// ```
#[proc_macro_attribute]
pub fn test(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let mut limit = 30u32;
    let options = syn::meta::parser(|option| {
        if !option.path.is_ident("timeout") {
            return Err(option.error("the only option of a test is `timeout = seconds`"));
        }
        limit = option.value()?.parse::<syn::LitInt>()?.base10_parse()?;
        Ok(())
    });
    parse_macro_input!(arguments with options);

    let function = parse_macro_input!(item as ItemFn);
    let name = &function.sig.ident;
    let argument = match function.sig.inputs.len() {
        0 => quote! {},
        1 => quote! { ::vsferris::testing::TestArgument::provide(test) },
        _ => {
            return syn::Error::new_spanned(
                &function.sig.inputs,
                "a test takes nothing, a ServerApi or a Test",
            )
            .to_compile_error()
            .into();
        }
    };
    let finish = function.sig.asyncness.map(|_| quote! { .await });
    let prefix = format!("t|{limit}|");
    quote! {
        #[allow(dead_code)]
        #function
        #[allow(unexpected_cfgs)]
        const _: () = {
            // The editor sets `rust_analyzer`, and would otherwise grey the test out.
            #[cfg(any(vsferris_test, rust_analyzer))]
            #[unsafe(export_name = ::core::concat!(#prefix, ::core::module_path!(), "::", ::core::stringify!(#name)))]
            extern "C" fn shim() -> i32 {
                ::vsferris::testing::step(#limit, |test| {
                    ::std::boxed::Box::pin(async move {
                        ::vsferris::testing::Outcome::check(#name(#argument) #finish)
                    })
                })
            }
        };
    }
    .into()
}
