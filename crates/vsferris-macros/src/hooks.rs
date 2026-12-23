// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Functions the game calls without being asked to by hand. Each attribute exports an entry
//! point, and the build writes the C# that calls it at the right moment.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{
    Attribute, FnArg, GenericArgument, Ident, ItemFn, LitFloat, LitInt, LitStr, Pat, Path,
    PathArguments, Signature, Token, Type,
};

#[derive(Clone, Copy)]
pub enum Kind {
    Event,
    Every,
    Command,
    Message,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Event, Kind::Every, Kind::Command, Kind::Message];

    pub fn attribute(self) -> &'static str {
        match self {
            Kind::Event => "on",
            Kind::Every => "every",
            Kind::Command => "command",
            Kind::Message => "on_message",
        }
    }
}

/// The class whose method is hooked.
pub struct Owner<'a> {
    pub base: &'a Ident,
    pub self_type: &'a Type,
    pub class: &'a str,
}

pub fn takes_this(signature: &Signature) -> bool {
    matches!(
        signature.inputs.iter().nth(1),
        Some(FnArg::Typed(typed))
            if matches!(typed.pat.as_ref(), Pat::Ident(pattern) if pattern.ident == "this" || pattern.ident == "_this")
    )
}

pub fn free(kind: Kind, arguments: TokenStream, function: &ItemFn) -> syn::Result<TokenStream> {
    if function.sig.receiver().is_some() {
        return Err(syn::Error::new_spanned(
            &function.sig,
            format!(
                "a method with `#[{}]` belongs in a `#[vsferris::class]` block",
                kind.attribute()
            ),
        ));
    }
    build(kind, arguments, &function.sig, None)
}

pub fn method(
    kind: Kind,
    attribute: &Attribute,
    signature: &Signature,
    owner: &Owner,
) -> syn::Result<TokenStream> {
    let name = kind.attribute();
    let block_entity = matches!(kind, Kind::Every) && owner.base == "BlockEntity";
    if owner.base != "ModSystem" && !block_entity {
        let belongs = match kind {
            Kind::Every => "a `ModSystem` or a `BlockEntity`",
            _ => "a `ModSystem`",
        };
        return Err(syn::Error::new_spanned(
            attribute,
            format!("`#[{name}]` belongs on a method of {belongs}, or on a free function"),
        ));
    }
    if signature
        .receiver()
        .is_none_or(|receiver| receiver.reference.is_none() || receiver.mutability.is_some())
    {
        return Err(syn::Error::new_spanned(
            signature,
            format!("a method with `#[{name}]` takes `&self`"),
        ));
    }
    let arguments = match &attribute.meta {
        syn::Meta::List(list) => list.tokens.clone(),
        _ => TokenStream::new(),
    };
    build(kind, arguments, signature, Some(owner))
}

fn build(
    kind: Kind,
    arguments: TokenStream,
    signature: &Signature,
    owner: Option<&Owner>,
) -> syn::Result<TokenStream> {
    match kind {
        Kind::Event => event(syn::parse2(arguments)?, signature, owner),
        Kind::Every => every(arguments, signature, owner),
        Kind::Command => command(syn::parse2(arguments)?, signature, owner),
        Kind::Message => message(signature, owner),
    }
}

// An export called once when `side` starts.
fn starting(
    side: &str,
    what: &str,
    owner: Option<&Owner>,
    signature: &Signature,
    body: TokenStream,
) -> TokenStream {
    let name = &signature.ident;
    let suffix = format!("|{what}");
    match owner {
        Some(owner) => {
            let prefix = format!("e|{side}|{}|{name}{suffix}", owner.class);
            let self_type = owner.self_type;
            quote! {
                const _: () = {
                    #[unsafe(export_name = #prefix)]
                    extern "C" fn shim(instance: u32) {
                        ::vsferris::rt::invoke::<#self_type>(instance, |_| {
                            #body
                        });
                    }
                };
            }
        }
        None => {
            let prefix = format!("e|{side}||");
            quote! {
                const _: () = {
                    #[unsafe(export_name = ::core::concat!(#prefix, ::core::module_path!(), "::", ::core::stringify!(#name), #suffix))]
                    extern "C" fn shim() {
                        #body
                    }
                };
            }
        }
    }
}

// The function as a value, a method bound to the object it was found on.
fn handler(owner: Option<&Owner>, name: &Ident) -> TokenStream {
    match owner {
        Some(owner) => {
            let self_type = owner.self_type;
            quote! { ::vsferris::rt::on(<#self_type>::#name) }
        }
        None => quote! { #name },
    }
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

fn event(path: Path, signature: &Signature, owner: Option<&Owner>) -> syn::Result<TokenStream> {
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
    let event = Ident::new(&format!("on_{bare}"), written.span());
    let api = format_ident!("{side}_api");
    let handler = handler(owner, &signature.ident);
    let body = quote_spanned! {event.span()=>
        ::vsferris::#api().expect("the game's API").event().#event(#handler);
    };
    let shim = starting(side, &event.to_string(), owner, signature, body);
    let names = format_ident!(
        "{}",
        if side == "server" {
            "__ServerEvents"
        } else {
            "__ClientEvents"
        }
    );
    // Only for editors: the name as written, where they can complete and explain it. It comes
    // first, being where they look for what was typed.
    Ok(quote! {
        #[allow(unexpected_cfgs)]
        const _: () = {
            #[cfg(rust_analyzer)]
            use ::vsferris::__private::#names::#written;
        };
        #shim
    })
}

fn milliseconds(arguments: TokenStream) -> syn::Result<u32> {
    let usage = "expected a period such as `500ms` or `2s`";
    let (value, suffix, span) = if let Ok(whole) = syn::parse2::<LitInt>(arguments.clone()) {
        (
            whole.base10_parse::<f64>()?,
            whole.suffix().to_owned(),
            whole.span(),
        )
    } else if let Ok(part) = syn::parse2::<LitFloat>(arguments.clone()) {
        (
            part.base10_parse::<f64>()?,
            part.suffix().to_owned(),
            part.span(),
        )
    } else {
        return Err(syn::Error::new_spanned(arguments, usage));
    };
    let scale = match suffix.as_str() {
        "ms" => 1.0,
        "s" => 1000.0,
        _ => return Err(syn::Error::new(span, usage)),
    };
    let period = (value * scale).round();
    if period >= 1.0 && period <= f64::from(i32::MAX) {
        Ok(period as u32)
    } else {
        Err(syn::Error::new(span, "a period is at least 1ms"))
    }
}

fn every(
    arguments: TokenStream,
    signature: &Signature,
    owner: Option<&Owner>,
) -> syn::Result<TokenStream> {
    let period = milliseconds(arguments)?;
    let name = &signature.ident;
    let wanted =
        usize::from(owner.is_some()) + usize::from(owner.is_some() && takes_this(signature));
    if signature.inputs.len() != wanted {
        return Err(syn::Error::new_spanned(
            &signature.inputs,
            "a repeated function takes nothing, or `&self` and `this`",
        ));
    }
    Ok(match owner {
        Some(owner) => {
            let mode = format_ident!(
                "{}",
                if takes_this(signature) {
                    "with_this"
                } else {
                    "bare"
                }
            );
            let export = format!("r|{period}|{}|{name}", owner.class);
            let self_type = owner.self_type;
            quote! {
                const _: () = {
                    #[unsafe(export_name = #export)]
                    extern "C" fn shim(instance: u32, slots: *mut u64) {
                        #[allow(unused_unsafe, unused_variables)]
                        unsafe {
                            ::vsferris::rt::invoke::<#self_type>(instance, |object| {
                                ::vsferris::__vs_call!(#mode, <#self_type>::#name, object, slots);
                            })
                        }
                    }
                };
            }
        }
        None => {
            let prefix = format!("r|{period}||");
            quote! {
                const _: () = {
                    #[unsafe(export_name = ::core::concat!(#prefix, ::core::module_path!(), "::", ::core::stringify!(#name)))]
                    extern "C" fn shim() {
                        #name();
                    }
                };
            }
        }
    })
}

struct Command {
    name: LitStr,
    description: LitStr,
    privilege: Option<LitStr>,
}

impl Parse for Command {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let usage = "expected `#[command(\"name\", \"description-key\", privilege = \"..\")]`";
        let text = |input: ParseStream| {
            input
                .parse::<LitStr>()
                .map_err(|error| syn::Error::new(error.span(), usage))
        };
        let name = text(input)?;
        input.parse::<Token![,]>()?;
        let description = text(input)?;
        let mut privilege = None;
        if input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let key: Ident = input.parse()?;
            if key != "privilege" {
                return Err(syn::Error::new(key.span(), usage));
            }
            input.parse::<Token![=]>()?;
            privilege = Some(text(input)?);
            input.parse::<Option<Token![,]>>()?;
        }
        Ok(Self {
            name,
            description,
            privilege,
        })
    }
}

// The name of a type, and the name of the type it wraps if it is an `Option`.
fn type_name(of: &Type) -> (String, Option<String>) {
    let Type::Path(path) = of else {
        return (String::new(), None);
    };
    let Some(last) = path.path.segments.last() else {
        return (String::new(), None);
    };
    let inner = match &last.arguments {
        PathArguments::AngleBracketed(generics) => generics.args.first().and_then(|a| match a {
            GenericArgument::Type(inner) => Some(type_name(inner).0),
            _ => None,
        }),
        _ => None,
    };
    (last.ident.to_string(), inner)
}

fn command(
    command: Command,
    signature: &Signature,
    owner: Option<&Owner>,
) -> syn::Result<TokenStream> {
    let mut parsers = Vec::new();
    let mut values = Vec::new();
    let mut bindings = Vec::new();
    let mut needs_player = false;
    let typed = signature.inputs.iter().filter_map(|input| match input {
        FnArg::Typed(typed) => Some(typed),
        FnArg::Receiver(_) => None,
    });
    for (position, parameter) in typed.enumerate() {
        let written = match parameter.pat.as_ref() {
            Pat::Ident(pattern) => pattern.ident.to_string().trim_start_matches('_').to_owned(),
            _ => format!("argument{position}"),
        };
        let binding = format_ident!("argument{position}");
        values.push(quote! { #binding });
        let (kind, inner) = type_name(&parameter.ty);
        if kind == "ServerPlayer" {
            needs_player = true;
            bindings.push(quote! { let #binding = ::vsferris::commands::caller(&call); });
            continue;
        }
        if kind == "TextCommandCallingArgs" {
            bindings.push(quote! { let #binding = ::core::clone::Clone::clone(&call); });
            continue;
        }
        let optional = kind == "Option";
        let wanted = inner.filter(|_| optional).unwrap_or(kind);
        let parser = match wanted.as_str() {
            "String" if written == "rest" => "all",
            "String" => "word",
            "i32" => "int",
            "i64" => "long",
            "f32" => "float",
            "f64" => "double",
            "bool" => "bool",
            _ => {
                return Err(syn::Error::new(
                    parameter.ty.span(),
                    "a command takes `String`, `i32`, `i64`, `f32`, `f64`, `bool`, an `Option` \
                     of one, `ServerPlayer` or `TextCommandCallingArgs`",
                ));
            }
        };
        let parser = format_ident!("{}{parser}", if optional { "optional_" } else { "" });
        let index = parsers.len() as i32;
        let read = format_ident!("{}", if optional { "optional" } else { "required" });
        bindings.push(quote! { let #binding = ::vsferris::commands::#read(&call, #index); });
        parsers.push(quote! { &parsers.#parser(#written) });
    }

    let Command {
        name,
        description,
        privilege,
    } = command;
    let like = format!("{}-cmd-desc", name.value());
    let (description, watched) =
        crate::text::label(&description, "a command's description", &like)?;
    let privilege = privilege.unwrap_or_else(|| LitStr::new("chat", Span::call_site()));
    let function = &signature.ident;
    let (state, call) = match owner {
        Some(owner) => {
            let self_type = owner.self_type;
            (
                quote! { let state = ::vsferris::rt::current::<#self_type>(); },
                quote! { <#self_type>::#function(&state, #(#values),*) },
            )
        }
        None => (quote! {}, quote! { #function(#(#values),*) }),
    };
    let with_args = (!parsers.is_empty()).then(|| {
        quote! {
            let parsers = commands.parsers().expect("the command parsers");
            let command = command.with_args((#(#parsers,)*));
        }
    });
    let requires_player = needs_player.then(|| quote! { command.requires_player(); });
    let body = quote! {
        #(const _: &str = include_str!(#watched);)*
        let commands = ::vsferris::server_api().expect("the server API").chat_commands();
        let command = ::vsferris::commands::create(&commands, #name)
            .with_description(&::vsferris::commands::described(#description))
            .requires_privilege(#privilege);
        #requires_player
        #with_args
        #state
        command.handle_with(move |call: ::vsferris::api::common::TextCommandCallingArgs| {
            #(#bindings)*
            ::vsferris::commands::Reply::reply(#call)
        });
    };
    Ok(starting("server", "command", owner, signature, body))
}

fn message(signature: &Signature, owner: Option<&Owner>) -> syn::Result<TokenStream> {
    let parameters: Vec<&Type> = signature
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(typed) => Some(typed.ty.as_ref()),
            FnArg::Receiver(_) => None,
        })
        .collect();
    let (side, message) = match parameters[..] {
        [message] => ("client", message),
        [_, message] => ("server", message),
        _ => {
            return Err(syn::Error::new_spanned(
                &signature.inputs,
                "a message handler takes `(player: ServerPlayer, message: T)` on the server, or \
                 `(message: T)` on the client",
            ));
        }
    };
    let api = format_ident!("{side}_api");
    let subscribe = format_ident!(
        "on_{}_message",
        if side == "server" { "client" } else { "server" }
    );
    let handler = handler(owner, &signature.ident);
    let body = quote_spanned! {message.span()=>
        <#message as ::vsferris::Message>::channel()
            .#subscribe(&::vsferris::#api().expect("the game's API"), #handler);
    };
    Ok(starting(side, "message", owner, signature, body))
}
