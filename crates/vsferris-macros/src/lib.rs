// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The attributes of `vsferris`; use them through that crate.

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::{format_ident, quote, quote_spanned};
use syn::parse::{Parse, ParseStream};
use syn::{
    Attribute, FnArg, Ident, ImplItem, ImplItemFn, ItemFn, ItemImpl, LitStr, Pat, Path, Token,
    Type, parse_macro_input,
};

/// Makes a Rust type a subclass of a C# class: `#[class(Block)] impl Lantern { ... }`.
///
/// A method that takes `&self` and has the name of a C# member overrides it. Declare
/// `this: &Block` as the first argument to receive the C# object, or leave it out. A function
/// named `new` receives the arguments of the C# constructor; without one the type must implement
/// `Default`. Every other method is the mod's own; mark it `#[helper]` if its name is close to
/// that of an overridable one.
///
/// Blocks, items, entities, block entities, behaviors and AI tasks are registered with the game
/// under the type's name, or under what `#[class(Block, name = "Lantern")]` says.
///
/// In a `ModSystem`, `#[on(event)]` subscribes a method to a game event: see [`macro@on`].
#[proc_macro_attribute]
pub fn class(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let arguments = parse_macro_input!(arguments as ClassArguments);
    let block = parse_macro_input!(item as ItemImpl);
    let base = match arguments.base {
        Some(path) => last_segment(path),
        None => format_ident!("Object"),
    };
    expand(block, &base, true, arguments.name).into()
}

struct ClassArguments {
    base: Option<Path>,
    name: Option<LitStr>,
}

impl Parse for ClassArguments {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut arguments = ClassArguments {
            base: None,
            name: None,
        };
        while !input.is_empty() {
            let path: Path = input.parse()?;
            if path.is_ident("name") && input.peek(Token![=]) {
                input.parse::<Token![=]>()?;
                arguments.name = Some(input.parse()?);
            } else if arguments.base.is_none() {
                arguments.base = Some(path);
            } else {
                return Err(syn::Error::new_spanned(
                    path,
                    "expected `#[class(Base)]` or `#[class(Base, name = \"..\")]`",
                ));
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(arguments)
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
/// The event is one of `api.event()`'s, without its `on_`: the server's, or the client's when
/// written `client::name`. The arguments are those the event gives.
#[proc_macro_attribute]
pub fn on(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let path = parse_macro_input!(arguments as Path);
    let function = parse_macro_input!(item as ItemFn);
    let name = &function.sig.ident;
    let subscription = match Subscription::new(&path) {
        Ok(subscription) => subscription,
        Err(error) => return error.to_compile_error().into(),
    };
    if function.sig.receiver().is_some() {
        return syn::Error::new_spanned(
            &function.sig,
            "a method with `#[on]` belongs in a `#[vsferris::class(ModSystem)]` block",
        )
        .to_compile_error()
        .into();
    }
    let prefix = format!("e|{}||", subscription.side);
    let suffix = format!("|{}", subscription.event);
    let subscribe = subscription.call(quote! { #name });
    quote! {
        #function
        const _: () = {
            #[unsafe(export_name = ::core::concat!(#prefix, ::core::module_path!(), "::", ::core::stringify!(#name), #suffix))]
            extern "C" fn shim() {
                #subscribe
            }
        };
    }
    .into()
}

struct Subscription {
    side: &'static str,
    event: Ident,
}

// What an event used to be called here, or is called in C#.
const RENAMED: &[(&str, &str)] = &[
    ("player_create", "player_first_join"),
    ("player_join", "player_connecting"),
    ("player_now_playing", "player_loaded"),
    ("break_block", "block_breaking"),
    ("did_break_block", "block_broken"),
    ("did_place_block", "block_placed"),
    ("did_use_block", "block_used"),
    ("game_world_save", "world_save"),
];

impl Subscription {
    fn new(path: &Path) -> syn::Result<Self> {
        let segments: Vec<&Ident> = path.segments.iter().map(|s| &s.ident).collect();
        let (side, written) = match segments[..] {
            [event] => ("server", event),
            [side, event] if side == "client" => ("client", event),
            [side, event] if side == "server" => ("server", event),
            _ => {
                return Err(syn::Error::new_spanned(
                    path,
                    "expected an event, such as `player_loaded` or `client::level_finalize`",
                ));
            }
        };
        let text = written.to_string();
        let bare = text.strip_prefix("on_").unwrap_or(&text);
        if side == "server"
            && let Some((_, now)) = RENAMED.iter().find(|(before, _)| *before == bare)
        {
            return Err(syn::Error::new(
                written.span(),
                format!("`{bare}` is called `{now}` here"),
            ));
        }
        Ok(Self {
            side,
            event: Ident::new(&format!("on_{bare}"), written.span()),
        })
    }

    fn call(&self, handler: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
        let api = format_ident!("{}_api", self.side);
        let event = &self.event;
        quote_spanned! {event.span()=>
            ::vsferris::#api().expect("the game's API").event().#event(#handler);
        }
    }
}

/// Implements a C# interface: `#[implements(Renderer)] impl Outline { ... }`.
///
/// The type also needs `#[class]` or `#[class(SomeBase)]` on one of its `impl` blocks.
#[proc_macro_attribute]
pub fn implements(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let interface = last_segment(parse_macro_input!(arguments as Path));
    let block = parse_macro_input!(item as ItemImpl);
    expand(block, &interface, false, None).into()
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
            #[cfg(vsferris_test)]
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

fn last_segment(path: Path) -> Ident {
    match path.segments.into_iter().next_back() {
        Some(segment) => segment.ident,
        None => Ident::new("Object", Span::call_site()),
    }
}

fn expand(
    mut block: ItemImpl,
    base: &Ident,
    is_class: bool,
    registered: Option<LitStr>,
) -> proc_macro2::TokenStream {
    let self_type = block.self_ty.clone();
    let name = match self_type.as_ref() {
        Type::Path(path) => path.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    };
    let Some(name) = name else {
        return syn::Error::new_spanned(self_type, "expected `impl` of a named type")
            .to_compile_error();
    };
    if block.trait_.is_some() || !block.generics.params.is_empty() {
        return syn::Error::new_spanned(block, "expected a plain `impl Type` block")
            .to_compile_error();
    }

    let dispatch = format_ident!("__vs_{}", base);
    let mut errors = Vec::new();
    let mut members = Vec::new();
    for item in &mut block.items {
        let ImplItem::Fn(method) = item else {
            continue;
        };
        let helper = take_attribute(method, "helper").is_some();
        let subscribed: Vec<Attribute> =
            std::iter::from_fn(|| take_attribute(method, "on")).collect();
        if method.sig.receiver().is_none() {
            if let Some(attribute) = subscribed.first() {
                errors.push(syn::Error::new_spanned(
                    attribute,
                    "a method with `#[on]` takes `&self`",
                ));
            }
            continue;
        }
        if !subscribed.is_empty() {
            for attribute in &subscribed {
                match subscription(attribute, method, base, &self_type, &name) {
                    Ok(shim) => members.push(shim),
                    Err(error) => errors.push(error),
                }
            }
            continue;
        }
        if helper {
            continue;
        }
        let receiver = method.sig.receiver().expect("checked above");
        if receiver.reference.is_none() || receiver.mutability.is_some() {
            errors.push(syn::Error::new_spanned(
                receiver,
                "overrides take `&self`: the game calls back while they run. \
                 Keep changing state in a `Cell` or a `RefCell`",
            ));
            continue;
        }
        let method_name = &method.sig.ident;
        let mode = if takes_this(method) {
            format_ident!("with_this")
        } else {
            format_ident!("bare")
        };
        let wanted = method_name.to_string();
        let check = quote_spanned! {method_name.span()=>
            const _: () = ::vsferris::#dispatch!(@overrides).check(#wanted);
        };
        members.push(quote! {
            #check
            ::vsferris::#dispatch!(@fn #method_name #mode #self_type, #name, #method_name);
        });
    }

    let declaration = if is_class {
        let constructed = block.items.iter().any(|item| {
            matches!(item, ImplItem::Fn(method)
                if method.sig.ident == "new" && method.sig.receiver().is_none())
        });
        let arm = format_ident!(
            "{}",
            if constructed {
                "class"
            } else {
                "class_default"
            }
        );
        let renamed = registered.map(|registered| {
            let export = format!("g|{name}|{}", registered.value());
            quote! {
                const _: () = {
                    #[unsafe(export_name = #export)]
                    extern "C" fn shim() {}
                };
            }
        });
        quote! {
            impl ::vsferris::rt::RustClass for #self_type {
                const ID: &'static str = #name;
            }
            impl ::vsferris::rt::TypeArgument for #self_type {
                const NAME: &'static str = ::core::concat!("rust:", #name);
            }
            ::vsferris::#dispatch!(@#arm #self_type, #name);
            #renamed
        }
    } else {
        quote! { ::vsferris::#dispatch!(@implements #self_type, #name); }
    };

    let errors = errors.iter().map(syn::Error::to_compile_error);
    quote! {
        // Names and signatures of overrides are the game's to choose.
        #[allow(clippy::wrong_self_convention, clippy::too_many_arguments)]
        #block
        #declaration
        #(#members)*
        #(#errors)*
    }
}

fn take_attribute(method: &mut ImplItemFn, name: &str) -> Option<Attribute> {
    let found = method.attrs.iter().position(|attribute| {
        attribute
            .path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == name)
    })?;
    Some(method.attrs.remove(found))
}

fn subscription(
    attribute: &Attribute,
    method: &ImplItemFn,
    base: &Ident,
    self_type: &Type,
    class: &str,
) -> syn::Result<proc_macro2::TokenStream> {
    if base != "ModSystem" {
        return Err(syn::Error::new_spanned(
            attribute,
            "`#[on]` belongs in a `#[vsferris::class(ModSystem)]` block or on a free function",
        ));
    }
    let subscription = Subscription::new(&attribute.parse_args::<Path>()?)?;
    let method = &method.sig.ident;
    let export = format!(
        "e|{}|{class}|{method}|{}",
        subscription.side, subscription.event
    );
    let subscribe = subscription.call(quote! { ::vsferris::rt::on(<#self_type>::#method) });
    Ok(quote! {
        const _: () = {
            #[unsafe(export_name = #export)]
            extern "C" fn shim(instance: u32) {
                ::vsferris::rt::invoke::<#self_type>(instance, |_| {
                    #subscribe
                });
            }
        };
    })
}

fn takes_this(method: &ImplItemFn) -> bool {
    let second = method.sig.inputs.iter().nth(1);
    matches!(
        second,
        Some(FnArg::Typed(typed))
            if matches!(typed.pat.as_ref(), Pat::Ident(pattern) if pattern.ident == "this" || pattern.ident == "_this")
    )
}
