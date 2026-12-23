// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Calls an override with the parameters it declares, out of those the game passes.

use proc_macro2::{Ident, TokenStream};
use quote::quote;
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::{Expr, Token, bracketed};

// `[declared names] mode, method, object, slots, name = expression, ..`
struct Call {
    declared: Vec<Ident>,
    mode: Ident,
    method: Expr,
    object: Ident,
    slots: Ident,
    given: Vec<(Ident, Expr)>,
}

impl Parse for Call {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let list;
        bracketed!(list in input);
        let mut declared = Vec::new();
        while !list.is_empty() {
            declared.push(list.call(Ident::parse_any)?);
        }
        let mode = input.parse()?;
        input.parse::<Token![,]>()?;
        let method = input.parse()?;
        input.parse::<Token![,]>()?;
        let object = input.parse()?;
        input.parse::<Token![,]>()?;
        let slots = input.parse()?;
        let mut given = Vec::new();
        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let name = input.call(Ident::parse_any)?;
            input.parse::<Token![=]>()?;
            given.push((name, input.parse()?));
        }
        Ok(Self {
            declared,
            mode,
            method,
            object,
            slots,
            given,
        })
    }
}

// `_slot`, `r#type` and `value_` name the same parameter as `slot`, `type` and `value`.
fn plain(name: &Ident) -> String {
    name.unraw().to_string().trim_matches('_').to_owned()
}

pub fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let Call {
        declared,
        mode,
        method,
        object,
        slots,
        given,
    } = syn::parse2(input)?;

    let found: Vec<Option<&Expr>> = declared
        .iter()
        .map(|wanted| {
            let wanted = plain(wanted);
            given
                .iter()
                .find(|(name, _)| plain(name) == wanted)
                .map(|(_, value)| value)
        })
        .collect();
    let arguments: Vec<&Expr> = match found.iter().copied().collect::<Option<Vec<_>>>() {
        Some(by_name) => by_name,
        // All of them, in order, under names of the mod's own.
        None if declared.len() == given.len() => given.iter().map(|(_, value)| value).collect(),
        None => {
            let unknown = found
                .iter()
                .zip(&declared)
                .find_map(|(found, name)| found.is_none().then_some(name))
                .expect("one was not found");
            let names: Vec<String> = given.iter().map(|(name, _)| plain(name)).collect();
            let offered = if names.is_empty() {
                "the game passes this method nothing".to_owned()
            } else {
                format!(
                    "the game passes it {}. Take any of them by these names, or all of them in order",
                    names.join(", ")
                )
            };
            return Err(syn::Error::new(
                unknown.span(),
                format!("there is no parameter `{unknown}` here: {offered}"),
            ));
        }
    };

    // A wrong type is reported where the mod wrote the parameter. Only the location moves: the
    // names still resolve where the class macro wrote them.
    let arguments = arguments.iter().zip(&declared).map(|(value, name)| {
        quote! { #value }
            .into_iter()
            .map(|mut token| {
                token.set_span(token.span().located_at(name.span()));
                token
            })
            .collect::<TokenStream>()
    });
    Ok(quote! {
        ::vsferris::__vs_call!(#mode, #method, #object, #slots #(, #arguments)*)
    })
}
