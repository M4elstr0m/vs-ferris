// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `#[vsferris::export]`, an entry point other mods call, and `#[vsferris::event]`, something they
//! subscribe to. Each leaves a record of its signature that the build writes the C# from.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{
    Attribute, Expr, ExprLit, Fields, FnArg, GenericArgument, ItemFn, ItemStruct, Lit, LitStr,
    Meta, Pat, PathArguments, ReturnType, Type, parse_quote,
};

// Between the fields of a record, and after it.
const FIELD: &str = "\u{1f}";
const END: &str = "\u{1e}";

// The type a parameter is received as, and how the function is given it.
fn received(written: &Type, value: TokenStream) -> syn::Result<(Type, TokenStream)> {
    if let Type::Reference(reference) = written {
        if let Some(mutable) = &reference.mutability {
            return Err(syn::Error::new_spanned(
                mutable,
                "an exported function cannot change what the caller holds",
            ));
        }
        return Ok((owned(&reference.elem), quote! { &#value }));
    }
    // `Option<&str>` is received as `Option<String>` and lent.
    if let Type::Path(path) = written
        && let Some(last) = path.path.segments.last()
        && last.ident == "Option"
        && let PathArguments::AngleBracketed(generics) = &last.arguments
        && let Some(GenericArgument::Type(Type::Reference(inner))) = generics.args.first()
        && inner.mutability.is_none()
    {
        let held = owned(&inner.elem);
        let lend = match inner.elem.as_ref() {
            Type::Path(path) if path.path.is_ident("str") => quote! { #value.as_deref() },
            Type::Slice(_) => quote! { #value.as_deref() },
            _ => quote! { #value.as_ref() },
        };
        return Ok((parse_quote!(::core::option::Option<#held>), lend));
    }
    Ok((written.clone(), value))
}

fn owned(borrowed: &Type) -> Type {
    match borrowed {
        Type::Path(path) if path.path.is_ident("str") => parse_quote!(::std::string::String),
        Type::Slice(slice) => {
            let element = &slice.elem;
            parse_quote!(::std::vec::Vec<#element>)
        }
        other => other.clone(),
    }
}

fn documentation(attributes: &[Attribute]) -> String {
    let lines: Vec<String> = attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("doc"))
        .filter_map(|attribute| match &attribute.meta {
            Meta::NameValue(pair) => match &pair.value {
                Expr::Lit(ExprLit {
                    lit: Lit::Str(text),
                    ..
                }) => Some(text.value()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let lines: Vec<&str> = lines
        .iter()
        .map(|line| line.strip_prefix(' ').unwrap_or(line))
        .collect();
    // The two characters that end a field and a record.
    lines.join("\n").replace(['\u{1f}', '\u{1e}'], " ")
}

pub fn expand(arguments: TokenStream, function: &ItemFn) -> syn::Result<TokenStream> {
    let refuse = |what: &dyn quote::ToTokens, why: &str| Err(syn::Error::new_spanned(what, why));
    if !arguments.is_empty() {
        return refuse(&arguments, "`#[export]` takes no options");
    }
    let signature = &function.sig;
    if let Some(receiver) = signature.receiver() {
        return refuse(
            receiver,
            "an exported function is a free function; keep what it shares in a `thread_local!`",
        );
    }
    if !signature.generics.params.is_empty() {
        return refuse(&signature.generics, "an exported function is not generic");
    }
    if let Some(keyword) = &signature.asyncness {
        return refuse(keyword, "an exported function cannot be `async`");
    }

    let name = &signature.ident;
    let written_name = name.to_string();
    let plain_name = written_name.trim_start_matches("r#").to_owned();
    let answer: Type = match &signature.output {
        ReturnType::Default => parse_quote!(()),
        ReturnType::Type(_, ty) => ty.as_ref().clone(),
    };

    let docs = documentation(&function.attrs);
    let mut record: Vec<TokenStream> = vec![quote! { #plain_name, #FIELD, #docs, #FIELD }];
    record.push(quote_spanned! {answer.span()=>
        <#answer as ::vsferris::exports::Returned>::CODE[0],
        <#answer as ::vsferris::exports::Returned>::CODE[1],
        <#answer as ::vsferris::exports::Returned>::CODE[2],
        <#answer as ::vsferris::exports::Returned>::CODE[3],
        <#answer as ::vsferris::exports::Returned>::CODE[4]
    });
    let mut loads = Vec::new();
    let mut values = Vec::new();
    let mut widths = vec![quote! { 0 }];
    let typed = signature.inputs.iter().filter_map(|input| match input {
        FnArg::Typed(typed) => Some(typed),
        FnArg::Receiver(_) => None,
    });
    for (position, parameter) in typed.enumerate() {
        let Pat::Ident(pattern) = parameter.pat.as_ref() else {
            return refuse(&parameter.pat, "name this parameter: C# callers see it");
        };
        let shown = pattern.ident.to_string();
        let shown = shown.trim_start_matches("r#").trim_matches('_');
        let shown = if shown.is_empty() {
            format!("argument{position}")
        } else {
            shown.to_owned()
        };
        let binding = format_ident!("argument{position}");
        let (held, value) = received(&parameter.ty, quote! { #binding })?;
        let span = parameter.ty.span();
        record.push(quote_spanned! {span=>
            #FIELD, #shown, #FIELD,
            <#held as ::vsferris::exports::Argument>::CODE[0],
            <#held as ::vsferris::exports::Argument>::CODE[1],
            <#held as ::vsferris::exports::Argument>::CODE[2],
            <#held as ::vsferris::exports::Argument>::CODE[3]
        });
        let before = widths.clone();
        loads.push(quote_spanned! {span=>
            let #binding = <#held as ::vsferris::rt::Slot>::load(slots.add(#(#before)+*));
        });
        widths.push(quote! { <#held as ::vsferris::rt::Slot>::WIDTH });
        values.push(value);
    }
    record.push(quote! { #END });

    let record = described(&record);
    let export = LitStr::new(&format!("x|{plain_name}"), Span::call_site());
    let call = quote_spanned! {answer.span()=>
        ::vsferris::exports::Returned::give(#name(#(#values),*), slots);
    };
    Ok(quote! {
        const _: () = {
            #record

            #[unsafe(export_name = #export)]
            extern "C" fn shim(slots: *mut u64) {
                // SAFETY: the host lays the arguments out as the record says, and leaves room for
                // the answer.
                #[allow(unused_unsafe, unused_variables)]
                unsafe {
                    #(#loads)*
                    #call
                }
            }
        };
    })
}

// The pieces of a record joined into the module, where the build reads them.
fn described(parts: &[TokenStream]) -> TokenStream {
    quote! {
        const PARTS: &[&str] = &[#(#parts),*];
        const LENGTH: usize = ::vsferris::exports::length(PARTS);
        #[cfg(target_arch = "wasm32")]
        #[used]
        #[unsafe(link_section = "vsferris.exports")]
        static RECORD: [u8; LENGTH] = ::vsferris::exports::joined::<LENGTH>(PARTS);
    }
}

pub fn event(arguments: TokenStream, item: &ItemStruct) -> syn::Result<TokenStream> {
    let refuse = |what: &dyn quote::ToTokens, why: &str| Err(syn::Error::new_spanned(what, why));
    if !arguments.is_empty() {
        return refuse(&arguments, "`#[event]` takes no options");
    }
    if !item.generics.params.is_empty() {
        return refuse(
            &item.generics,
            "an event has no generic parameters or lifetimes",
        );
    }
    if matches!(item.fields, Fields::Unnamed(_)) {
        return refuse(
            &item.fields,
            "name the fields of an event: C# subscribers see the names",
        );
    }

    let name = &item.ident;
    let plain_name = name.to_string().trim_start_matches("r#").to_owned();
    let tag = format!("@{plain_name}");
    let docs = documentation(&item.attrs);
    let mut record = vec![quote! { #tag, #FIELD, #docs, #FIELD, "v" }];
    let mut widths = Vec::new();
    let mut stores = Vec::new();
    for field in &item.fields {
        let Some(named) = &field.ident else { continue };
        let shown = named.to_string();
        let shown = shown.trim_start_matches("r#").trim_matches('_').to_owned();
        let held = &field.ty;
        let span = held.span();
        record.push(quote_spanned! {span=>
            #FIELD, #shown, #FIELD,
            <#held as ::vsferris::exports::Argument>::CODE[0],
            <#held as ::vsferris::exports::Argument>::CODE[1],
            <#held as ::vsferris::exports::Argument>::CODE[2],
            <#held as ::vsferris::exports::Argument>::CODE[3]
        });
        stores.push(quote_spanned! {span=>
            ::vsferris::rt::Slot::store(self.#named, slots.as_mut_ptr().add(at));
            at += <#held as ::vsferris::rt::Slot>::WIDTH;
        });
        widths.push(quote! { <#held as ::vsferris::rt::Slot>::WIDTH });
    }
    record.push(quote! { #END });

    let record = described(&record);
    let tag = LitStr::new(&plain_name, Span::call_site());
    let visibility = &item.vis;
    Ok(quote! {
        const _: () = {
            #record
        };

        impl #name {
            /// Tells every subscriber, one after the other, and returns once they all have run.
            /// A subscriber may call back into the mod, so let go of any `RefCell` first.
            #visibility fn fire(self) {
                // One more than is needed, as an event may hold nothing.
                const SLOTS: usize = 1 #(+ #widths)*;
                let mut slots = [0_u64; SLOTS];
                // SAFETY: each field is stored in the slots its width reserves, and the host
                // takes them as the record says.
                #[allow(unused_mut, unused_assignments, unused_variables)]
                unsafe {
                    let mut at = 0;
                    #(#stores)*
                    let host = ::vsferris::import!(@"ev", #tag, fn(slots: u32));
                    host(slots.as_mut_ptr() as usize as u32);
                }
            }
        }
    })
}
