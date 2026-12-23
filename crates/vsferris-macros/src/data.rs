// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What a mod keeps, sends and says.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{Expr, ExprLit, Fields, GenericArgument, ItemStruct, Lit, PathArguments, Token, Type};

// The mod's id and the file that says it, which cargo must watch.
pub fn mod_id() -> syn::Result<(String, String)> {
    let fail = |why: &str| syn::Error::new(Span::call_site(), why);
    let folder = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| fail("not built by cargo"))?;
    // The API's own documentation examples stand in no mod.
    if std::env::var("CARGO_PKG_NAME").is_ok_and(|name| name == "vsferris") {
        let manifest = std::path::Path::new(&folder).join("Cargo.toml");
        return Ok(("vsferris".into(), manifest.display().to_string()));
    }
    let path = std::path::Path::new(&folder).join("modinfo.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|_| fail("this needs the mod's modinfo.json, next to its Cargo.toml"))?;
    let info: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| fail(&format!("cannot read modinfo.json: {error}")))?;
    let field = |name: &str| info.get(name).and_then(|value| value.as_str());
    let id = match field("modid") {
        Some(id) => id.to_owned(),
        // As the game derives one from the name.
        None => field("name")
            .ok_or_else(|| fail("modinfo.json has neither a modid nor a name"))?
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_lowercase(),
    };
    Ok((id, path.display().to_string()))
}

pub fn message(item: &ItemStruct) -> syn::Result<TokenStream> {
    if !item.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &item.generics,
            "a message has no generic parameters",
        ));
    }
    let (id, file) = mod_id()?;
    let name = &item.ident;
    let channel = format!("{id}:{name}");
    let export = |side: &str| format!("e|register_{side}||{name}|message");
    let (server, client) = (export("server"), export("client"));
    let shim = |export: String, api: &str| {
        let api = syn::Ident::new(api, Span::call_site());
        quote! {
            const _: () = {
                #[unsafe(export_name = #export)]
                extern "C" fn shim() {
                    <#name as ::vsferris::Message>::channel()
                        .register(&::vsferris::#api().expect("the game's API"));
                }
            };
        }
    };
    let (server, client) = (shim(server, "server_api"), shim(client, "client_api"));
    Ok(quote! {
        #[derive(::vsferris::__private::serde::Serialize, ::vsferris::__private::serde::Deserialize)]
        #[serde(crate = "::vsferris::__private::serde")]
        #item
        impl ::vsferris::Message for #name {
            const CHANNEL: &'static str = #channel;
        }
        const _: &str = include_str!(#file);
        #server
        #client
    })
}

// What a `Cell<T>` or a `RefCell<T>` holds.
fn held(of: &Type) -> Option<(bool, &Type)> {
    let Type::Path(path) = of else {
        return None;
    };
    let last = path.path.segments.last()?;
    let cell = match last.ident.to_string().as_str() {
        "Cell" => true,
        "RefCell" => false,
        _ => return None,
    };
    let PathArguments::AngleBracketed(generics) = &last.arguments else {
        return None;
    };
    match generics.args.first()? {
        GenericArgument::Type(inner) => Some((cell, inner)),
        _ => None,
    }
}

pub fn saved(item: &ItemStruct) -> syn::Result<TokenStream> {
    let name = &item.ident;
    let Fields::Named(fields) = &item.fields else {
        return Err(syn::Error::new_spanned(
            name,
            "`Saved` is for structs with named fields",
        ));
    };
    let mut save = Vec::new();
    let mut load = Vec::new();
    for field in &fields.named {
        let mut skip = false;
        for attribute in field.attrs.iter().filter(|a| a.path().is_ident("saved")) {
            attribute.parse_nested_meta(|option| {
                skip = option.path.is_ident("skip");
                if skip {
                    Ok(())
                } else {
                    Err(option.error("the only option is `#[saved(skip)]`"))
                }
            })?;
        }
        if skip {
            continue;
        }
        let Some((cell, inner)) = held(&field.ty) else {
            return Err(syn::Error::new_spanned(
                &field.ty,
                "a saved field is a `Cell` or a `RefCell`, so that loading can fill it; mark \
                 others `#[saved(skip)]`",
            ));
        };
        let field = field.ident.as_ref().expect("named");
        let key = field.to_string();
        // The game keeps a block entity's position and block under these.
        if matches!(key.as_str(), "posx" | "posy" | "posz" | "blockCode") {
            return Err(syn::Error::new_spanned(
                field,
                "the game already saves something under this name",
            ));
        }
        let (read, write) = if cell {
            (
                quote! { &self.#field.get() },
                quote! { self.#field.set(value) },
            )
        } else {
            (
                quote! { &*self.#field.borrow() },
                quote! { *self.#field.borrow_mut() = value },
            )
        };
        // The game's own attribute for what it has one, JSON for the rest.
        let native = match inner {
            Type::Path(path) => path.path.get_ident().map(ToString::to_string),
            _ => None,
        };
        let suffix = match native.as_deref() {
            Some("bool") => Some("bool"),
            Some("i32") => Some("int"),
            Some("i64") => Some("long"),
            Some("f32") => Some("float"),
            Some("f64") => Some("double"),
            Some("String") => Some("string"),
            _ => None,
        };
        match suffix {
            Some(suffix) => {
                let set = syn::Ident::new(&format!("set_{suffix}"), Span::call_site());
                let get = syn::Ident::new(&format!("get_{suffix}"), Span::call_site());
                let value = match (suffix, cell) {
                    ("string", false) => quote! { &self.#field.borrow() },
                    ("string", true) => {
                        return Err(syn::Error::new_spanned(
                            field,
                            "keep a `String` in a `RefCell`",
                        ));
                    }
                    (_, true) => quote! { self.#field.get() },
                    (_, false) => quote! { *self.#field.borrow() },
                };
                save.push(quote! { tree.#set(#key, #value); });
                load.push(quote! {
                    if tree.has_attribute(#key) {
                        let value = tree.#get(#key);
                        #write;
                    }
                });
            }
            None => {
                save.push(quote! { ::vsferris::saved::put(tree, #key, #read); });
                load.push(quote! {
                    if let Some(value) = ::vsferris::saved::take::<#inner>(tree, #key) {
                        #write;
                    }
                });
            }
        }
    }

    let export = |what: &str| format!("s|{name}|{what}");
    let shim = |what: &str, method: &str| {
        let export = export(what);
        let method = syn::Ident::new(method, Span::call_site());
        quote! {
            const _: () = {
                #[unsafe(export_name = #export)]
                extern "C" fn shim(instance: u32, slots: *mut u64) {
                    #[allow(unused_unsafe)]
                    unsafe {
                        ::vsferris::rt::invoke::<#name>(instance, |state| {
                            ::vsferris::Saved::#method(state, &::vsferris::rt::this(slots))
                        })
                    }
                }
            };
        }
    };
    let (saving, loading) = (shim("save", "save_to"), shim("load", "load_from"));
    Ok(quote! {
        impl ::vsferris::Saved for #name {
            fn save_to(&self, tree: &::vsferris::api::datastructures::ITreeAttribute) {
                #(#save)*
            }
            fn load_from(&self, tree: &::vsferris::api::datastructures::ITreeAttribute) {
                #(#load)*
            }
        }
        #saving
        #loading
    })
}

pub fn translate(input: TokenStream) -> syn::Result<TokenStream> {
    let arguments = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input)?;
    let mut arguments = arguments.into_iter();
    let Some(Expr::Lit(ExprLit {
        lit: Lit::Str(key), ..
    })) = arguments.next()
    else {
        return Err(syn::Error::new(
            Span::call_site(),
            "expected `t!(\"key\", ..)`",
        ));
    };
    let (id, file) = mod_id()?;
    let key = key.value();
    let key = if key.contains(':') {
        key
    } else {
        format!("{id}:{key}")
    };
    let arguments = arguments.map(|a| quote! { ::vsferris::commands::argument(&(#a)) });
    Ok(quote! {{
        const _: &str = include_str!(#file);
        ::vsferris::api::config::Lang::get(#key, &[#(#arguments),*])
    }})
}
