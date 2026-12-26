// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What an editor offers while a method's name is typed: an implementation of a trait holding
//! every method of the base, made from the block as written, which is often not yet code.

use proc_macro2::{Delimiter, Group, Ident, Span, TokenStream, TokenTree};
use quote::quote;

use crate::text::in_editor;

// Methods under these are the author's own, or called by something else than the base.
const OWN: [&str; 6] = ["helper", "on", "every", "command", "on_message", "export"];

pub fn offer(base: &Ident, item: &TokenStream) -> Option<TokenStream> {
    if !in_editor() {
        return None;
    }
    let (self_type, body) = block(item)?;
    let dispatch = Ident::new(&format!("__vs_{base}"), Span::call_site());
    let members = members(body);
    Some(quote! {
        const _: () = {
            ::vsferris::#dispatch!(@editor []);
            impl __VsOverridable for #self_type { #members }
        };
    })
}

// The type and the body of a plain `impl Type { .. }`.
fn block(item: &TokenStream) -> Option<(TokenStream, TokenStream)> {
    let tokens: Vec<TokenTree> = item.clone().into_iter().collect();
    let start = tokens.iter().position(|token| is(token, "impl"))?;
    let (TokenTree::Group(body), head) = tokens.split_last()? else {
        return None;
    };
    let self_type = &head[start + 1..];
    let plain = !self_type
        .iter()
        .any(|token| is(token, "for") || punct(token, '<'));
    (plain && body.delimiter() == Delimiter::Brace)
        .then(|| (self_type.iter().cloned().collect(), body.stream()))
}

// The methods written so far, so that they are no longer offered, without their bodies, so that
// what is typed inside one is completed where it stands. What is half written stays.
fn members(body: TokenStream) -> TokenStream {
    let mut kept = TokenStream::new();
    let mut head = Vec::new();
    for token in body {
        let block =
            matches!(&token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace);
        if !block && !punct(&token, ';') {
            head.push(token);
            continue;
        }
        let written = std::mem::take(&mut head);
        if block && belongs(&written) {
            kept.extend(written);
            kept.extend(quote!({ loop {} }));
        }
    }
    kept.extend(head);
    kept
}

// A method that may be the game's, or something that is not finished.
fn belongs(mut head: &[TokenTree]) -> bool {
    while let [hash, TokenTree::Group(attribute), rest @ ..] = head
        && punct(hash, '#')
    {
        let path = attribute
            .stream()
            .into_iter()
            .take_while(|token| !matches!(token, TokenTree::Group(_)));
        let name = path.filter_map(|token| match token {
            TokenTree::Ident(ident) => Some(ident),
            _ => None,
        });
        if name
            .last()
            .is_some_and(|name| OWN.iter().any(|own| name == own))
        {
            return false;
        }
        head = rest;
    }
    if let [visibility, rest @ ..] = head
        && is(visibility, "pub")
    {
        head = match rest {
            [TokenTree::Group(_), rest @ ..] => rest,
            rest => rest,
        };
    }
    match head {
        [
            keyword,
            TokenTree::Ident(_),
            TokenTree::Group(parameters),
            ..,
        ] if is(keyword, "fn") => takes_self(parameters),
        _ => true,
    }
}

fn takes_self(parameters: &Group) -> bool {
    parameters
        .stream()
        .into_iter()
        .take_while(|token| !punct(token, ','))
        .any(|token| is(&token, "self"))
}

fn is(token: &TokenTree, word: &str) -> bool {
    matches!(token, TokenTree::Ident(ident) if ident == word)
}

fn punct(token: &TokenTree, wanted: char) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_games_methods_and_what_is_half_written_are_kept() {
        let body = quote! {
            #[helper]
            fn mine(&self) {}
            #[vsferris::every(1s)]
            fn tick(&self) {}
            fn new() -> Self { Self }
            const LIMIT: i32 = 3;
            pub fn dispose(&self) { self.mine() }
            fn st
        };
        let kept = quote! {
            pub fn dispose(&self) { loop {} }
            fn st
        };
        assert_eq!(members(body).to_string(), kept.to_string());
    }

    #[test]
    fn a_name_typed_above_a_method_stays() {
        let body = quote! { st fn new() -> Self { Self } };
        let kept = quote! { st fn new() -> Self { loop {} } };
        assert_eq!(members(body).to_string(), kept.to_string());
    }

    #[test]
    fn only_a_plain_impl_is_offered_to() {
        assert!(block(&quote!(impl crate::Radio {})).is_some());
        assert!(
            block(&quote!(
                impl<T> Radio<T> {}
            ))
            .is_none()
        );
        assert!(
            block(&quote!(
                struct Radio {}
            ))
            .is_none()
        );
    }
}
