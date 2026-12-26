// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use proc_macro2::Span;
use quote::{format_ident, quote, quote_spanned};
use syn::parse::{Parse, ParseStream};
use syn::{
    Attribute, FnArg, Ident, ImplItem, ImplItemFn, ItemImpl, ItemStruct, LitStr, Pat, Path, Token,
    Type, parse_quote,
};

use crate::hooks::{self, Kind, Owner, takes_this};
use crate::text::in_editor;

pub struct Arguments {
    pub base: Option<Path>,
    pub name: Option<LitStr>,
}

impl Parse for Arguments {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut arguments = Arguments {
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

pub fn last_segment(path: Path) -> Ident {
    match path.segments.into_iter().next_back() {
        Some(segment) => segment.ident,
        None => Ident::new("Object", Span::call_site()),
    }
}

pub fn expand(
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
    // In an editor the base's name stands for its page of what can be written, not for the macro
    // that shares it.
    let dispatch = if in_editor() {
        Ident::new(&dispatch.to_string(), Span::call_site())
    } else {
        dispatch
    };
    let hint = hint(base, is_class);
    let mut errors = Vec::new();
    let mut members = Vec::new();
    for item in &mut block.items {
        let ImplItem::Fn(method) = item else {
            continue;
        };
        let helper = take_attribute(method, "helper").is_some();
        if let Some(export) = take_attribute(method, "export") {
            errors.push(syn::Error::new_spanned(
                export,
                "`#[export]` belongs on a free function, not on a method of a class",
            ));
            continue;
        }
        let hooked: Vec<(Kind, Attribute)> = Kind::ALL
            .into_iter()
            .flat_map(|kind| {
                std::iter::from_fn(|| take_attribute(method, kind.attribute()))
                    .map(|attribute| (kind, attribute))
                    .collect::<Vec<_>>()
            })
            .collect();
        if !hooked.is_empty() {
            for (kind, attribute) in &hooked {
                let owner = Owner {
                    base,
                    self_type: &self_type,
                    class: &name,
                };
                match hooks::method(*kind, attribute, &method.sig, &owner) {
                    Ok(shim) => members.push(shim),
                    Err(error) => errors.push(error),
                }
            }
            continue;
        }
        if method.sig.receiver().is_none() || helper {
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
        let mode = if takes_this(&method.sig) {
            format_ident!("with_this")
        } else {
            format_ident!("bare")
        };
        let wanted = method_name.to_string();
        let declared = declared(method, takes_this(&method.sig));
        let check = quote_spanned! {method_name.span()=>
            const _: () = ::vsferris::#dispatch!(@overrides).check(#wanted);
        };
        members.push(quote! {
            #check
            ::vsferris::#dispatch!(@fn #method_name #mode #self_type, #name, #method_name, [#(#declared)*]);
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
        // First: an editor completes the name where it first finds it in what the macro writes.
        #hint
        // Names and signatures of overrides are the game's to choose.
        #[allow(clippy::wrong_self_convention, clippy::too_many_arguments)]
        #block
        #declaration
        #(#members)*
        #(#errors)*
    }
}

// The parameters an override names, which are those it receives.
fn declared(method: &ImplItemFn, takes_this: bool) -> Vec<Ident> {
    method
        .sig
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(typed) => Some(typed),
            FnArg::Receiver(_) => None,
        })
        .skip(usize::from(takes_this))
        .map(|typed| match typed.pat.as_ref() {
            Pat::Ident(pattern) => pattern.ident.clone(),
            _ => Ident::new("_", proc_macro2::Span::call_site()),
        })
        .collect()
}

// Hovering the base's name shows what can be written under it, and typing it completes.
fn hint(base: &Ident, is_class: bool) -> Option<proc_macro2::TokenStream> {
    // Every object can be derived from, and nobody types that name.
    if base == "Object" {
        return None;
    }
    let module = Ident::new(
        if is_class { "bases" } else { "interfaces" },
        Span::call_site(),
    );
    Some(quote! {
        #[allow(unexpected_cfgs)]
        const _: () = {
            #[cfg(rust_analyzer)]
            #[allow(unused_imports)]
            use ::vsferris::__private::#module::#base;
        };
    })
}

/// `#[class(Base)]` on the type itself, for one that overrides nothing.
pub fn declare(item: &ItemStruct, base: &Ident, name: Option<LitStr>) -> proc_macro2::TokenStream {
    let ident = &item.ident;
    if !item.generics.params.is_empty() {
        return syn::Error::new_spanned(&item.generics, "a class has no generic parameters")
            .to_compile_error();
    }
    let declaration = expand(parse_quote!(impl #ident {}), base, true, name);
    quote! {
        #item
        #declaration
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
