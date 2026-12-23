// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `#[vsferris::screen]`: the dialog class a screen needs, written for it.

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Ident, ImplItem, ItemImpl, LitStr, Token, Type, parse_quote};

use crate::class;
use crate::data::mod_id;

#[derive(Default)]
pub struct Arguments {
    key: Option<Ident>,
    name: Option<LitStr>,
}

impl Parse for Arguments {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut arguments = Arguments::default();
        while !input.is_empty() {
            let option: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            match option.to_string().as_str() {
                "key" => arguments.key = Some(input.parse()?),
                "name" => arguments.name = Some(input.parse()?),
                _ => {
                    return Err(syn::Error::new(
                        option.span(),
                        "expected `key = J` or `name = \"..\"`",
                    ));
                }
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(arguments)
    }
}

const HOOKS: [&str; 3] = ["view", "opened", "closed"];

pub fn expand(arguments: Arguments, block: ItemImpl) -> syn::Result<TokenStream> {
    let self_type = block.self_ty.clone();
    let name = match self_type.as_ref() {
        Type::Path(path) if block.generics.params.is_empty() => {
            path.path.segments.last().map(|s| s.ident.clone())
        }
        _ => None,
    };
    let Some(name) = name else {
        return Err(syn::Error::new_spanned(
            &self_type,
            "a screen is a type without generic parameters",
        ));
    };
    let (hooks, own): (Vec<ImplItem>, Vec<ImplItem>) =
        block.items.iter().cloned().partition(|item| {
            matches!(item, ImplItem::Fn(method) if HOOKS.iter().any(|hook| method.sig.ident == hook))
        });
    if !hooks
        .iter()
        .any(|item| matches!(item, ImplItem::Fn(method) if method.sig.ident == "view"))
    {
        return Err(syn::Error::new_spanned(
            &self_type,
            "a screen needs `fn view(&self) -> Panel`",
        ));
    }
    let own = ItemImpl {
        items: own,
        ..block.clone()
    };

    let (id, file) = mod_id()?;
    let id = format!("{id}:{name}");
    let code = match arguments.key {
        Some(_) => quote! { ::core::option::Option::Some(::std::string::String::from(#id)) },
        None => quote! { ::core::option::Option::None },
    };
    // Without a `name` the controls settings show the type's, which is no key.
    let (title, watched) = match arguments.name {
        Some(written) => crate::text::label(&written, "a hot key's name", "tracker-key-name")?,
        None => (LitStr::new(&name.to_string(), name.span()), Vec::new()),
    };
    let hot_key = match arguments.key {
        Some(key) => quote! {
            ::core::option::Option::Some((::vsferris::api::client::GlKeys::#key, #title))
        },
        None => quote! { ::core::option::Option::None },
    };

    let dialog: ItemImpl = parse_quote! {
        impl #self_type {
            fn new(_api: ::vsferris::api::client::ClientApi) -> Self {
                ::core::default::Default::default()
            }

            fn toggle_key_combination_code(&self) -> ::core::option::Option<::std::string::String> {
                #code
            }

            fn on_gui_opened(&self, this: &::vsferris::api::client::GuiDialog) {
                this.base().on_gui_opened();
                ::vsferris::screens::draw(self, this);
                ::vsferris::Screen::opened(self);
            }

            fn on_gui_closed(&self, this: &::vsferris::api::client::GuiDialog) {
                this.base().on_gui_closed();
                ::vsferris::Screen::closed(self);
            }
        }
    };
    let dialog = class::expand(
        dialog,
        &format_ident!("GuiDialog", span = Span::call_site()),
        true,
        None,
    );
    let export = format!("e|client||{name}|screen");
    Ok(quote! {
        #own

        impl ::vsferris::Screen for #self_type {
            const SCREEN_ID: &'static str = #id;
            #(#hooks)*
        }

        #dialog

        const _: () = {
            const _: &str = include_str!(#file);
            #(const _: &str = include_str!(#watched);)*
            #[unsafe(export_name = #export)]
            extern "C" fn shim() {
                let api = ::vsferris::client_api().expect("the client API");
                let dialog = <#self_type as ::core::default::Default>::default().instantiate(api);
                ::vsferris::screens::install::<#self_type>(dialog, #hot_key);
            }
        };
    })
}
