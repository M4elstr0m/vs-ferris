// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The attributes of `vsferris`; use them through that crate.

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::{format_ident, quote, quote_spanned};
use syn::{
    FnArg, Ident, ImplItem, ImplItemFn, ItemFn, ItemImpl, Pat, Path, Type, parse_macro_input,
};

/// Makes a Rust type a subclass of a C# class: `#[class(Block)] impl Lantern { ... }`.
///
/// Every method in the block that takes `&self` overrides the C# member of the same name. Declare
/// `this: &Block` as the first argument to receive the C# object, or leave it out. A function
/// named `new` receives the arguments of the C# constructor; without one the type must implement
/// `Default`. Helper methods belong in a separate `impl` block.
#[proc_macro_attribute]
pub fn class(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let base = if arguments.is_empty() {
        format_ident!("Object")
    } else {
        last_segment(parse_macro_input!(arguments as Path))
    };
    let block = parse_macro_input!(item as ItemImpl);
    expand(&block, &base, true).into()
}

/// Implements a C# interface: `#[implements(IRenderer)] impl Outline { ... }`.
///
/// The type also needs `#[class]` or `#[class(SomeBase)]` on one of its `impl` blocks.
#[proc_macro_attribute]
pub fn implements(arguments: TokenStream, item: TokenStream) -> TokenStream {
    let interface = last_segment(parse_macro_input!(arguments as Path));
    let block = parse_macro_input!(item as ItemImpl);
    expand(&block, &interface, false).into()
}

/// Marks a function to run inside the game by `vsferris test`: a headless server loads the mod,
/// calls each test once the world is up and reports which passed. A test fails by panicking, as
/// with `assert!`, or when a call into the game throws outside `try_call`.
///
/// The function takes nothing or an `ICoreServerAPI`. It is left out of the mods you ship.
///
/// ```ignore
/// #[vsferris::test]
/// fn the_horn_is_registered(api: ICoreServerAPI) {
///     assert!(api.world().get_item("mymod:horn").is_some());
/// }
/// ```
#[proc_macro_attribute]
pub fn test(_arguments: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as ItemFn);
    let name = &function.sig.ident;
    let call = match function.sig.inputs.len() {
        0 => quote! { ::vsferris::rt::run_plain_test(#name) },
        1 => quote! { ::vsferris::rt::run_test(#name) },
        _ => {
            return syn::Error::new_spanned(
                &function.sig.inputs,
                "a test takes nothing or an ICoreServerAPI",
            )
            .to_compile_error()
            .into();
        }
    };
    quote! {
        #[allow(dead_code)]
        #function
        #[allow(unexpected_cfgs)]
        const _: () = {
            #[cfg(vsferris_test)]
            #[unsafe(export_name = ::core::concat!("t|", ::core::module_path!(), "::", ::core::stringify!(#name)))]
            extern "C" fn shim() {
                #call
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

fn expand(block: &ItemImpl, base: &Ident, is_class: bool) -> proc_macro2::TokenStream {
    let self_type = &block.self_ty;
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
    let methods: Vec<&ImplItemFn> = block
        .items
        .iter()
        .filter_map(|item| match item {
            ImplItem::Fn(method) => Some(method),
            _ => None,
        })
        .collect();

    let overrides = methods
        .iter()
        .filter(|method| method.sig.receiver().is_some())
        .map(|method| {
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
            quote! {
                #check
                ::vsferris::#dispatch!(@fn #method_name #mode #self_type, #name, #method_name);
            }
        });

    let declaration = if is_class {
        let constructed = methods
            .iter()
            .any(|method| method.sig.ident == "new" && method.sig.receiver().is_none());
        let arm = format_ident!(
            "{}",
            if constructed {
                "class"
            } else {
                "class_default"
            }
        );
        quote! {
            impl ::vsferris::rt::RustClass for #self_type {
                const ID: &'static str = #name;
            }
            impl ::vsferris::rt::TypeArgument for #self_type {
                const NAME: &'static str = ::core::concat!("rust:", #name);
            }
            ::vsferris::#dispatch!(@#arm #self_type, #name);
        }
    } else {
        quote! { ::vsferris::#dispatch!(@implements #self_type, #name); }
    };

    quote! {
        // Names and signatures of overrides are the game's to choose.
        #[allow(clippy::wrong_self_convention, clippy::too_many_arguments)]
        #block
        #declaration
        #(#overrides)*
    }
}

fn takes_this(method: &ImplItemFn) -> bool {
    let second = method.sig.inputs.iter().nth(1);
    matches!(
        second,
        Some(FnArg::Typed(typed))
            if matches!(typed.pat.as_ref(), Pat::Ident(pattern) if pattern.ident == "this" || pattern.ident == "_this")
    )
}
