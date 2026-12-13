//! ecad-merge-derive: `#[derive(Merge3)]`, a stored struct's three-way merge made from its definition.
//!
//! The derive writes `impl crate::merge::fields::Merge3 for T`: one struct literal that names every field, so
//! a field the merge does not handle stops the build, and a new field needs only its declaration (and how its
//! value is shown, when that is new). It is for `ecad-model`'s own types: the code it writes names
//! `crate::merge::fields`.
//!
//! Each field, by its `#[merge(..)]` attribute:
//! - none: merged as one value through `Fields::value`, its conflict id the object's, the key prefix and the
//!   field's name; its words the field's name with spaces (`cable_type` → `cable type`); its value shown
//!   through the `Shown` trait.
//! - `key = "…"`, `label = "…"`: the key or the words, where they are not the field's name.
//! - `show = path`: a `fn(&T, &[&Document]) -> String` that shows this field's value instead of `Shown`.
//! - `with = path`: a `fn(&mut Fields, &T, &T, &T) -> T` that merges the field itself (a property map, a list).
//! - `nested` or `nested = "…"`: a struct that derives `Merge3` too, merged field by field under the key prefix
//!   with `"…"` added (`datasheet.`).
//! - `target`: the target's value, never compared (an id the object keeps).
//! - `skip`: the field's default; the caller sets it after (texts read from a property bag).
//!
//! This crate excludes the merge itself (`ecad_model::merge`) and depends on no workspace crate. It is tested
//! through `ecad-model`'s merge tests, which run every derived merge.

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr, Path, parse_macro_input};

/// How one field is merged.
enum Mode {
    Value { key: String, label: String, show: Option<Path> },
    With(Path),
    Nested(String),
    Target,
    Skip,
}

/// The field's mode from its `#[merge(..)]` attributes.
fn mode(field: &syn::Field, name: &str) -> syn::Result<Mode> {
    let mut key = name.to_string();
    let mut label = name.replace('_', " ");
    let mut show = None;
    let mut other: Option<Mode> = None;
    for attr in field.attrs.iter().filter(|a| a.path().is_ident("merge")) {
        attr.parse_nested_meta(|m| {
            if m.path.is_ident("key") {
                key = m.value()?.parse::<LitStr>()?.value();
            } else if m.path.is_ident("label") {
                label = m.value()?.parse::<LitStr>()?.value();
            } else if m.path.is_ident("show") {
                show = Some(m.value()?.parse::<Path>()?);
            } else if m.path.is_ident("with") {
                other = Some(Mode::With(m.value()?.parse::<Path>()?));
            } else if m.path.is_ident("nested") {
                let prefix = if m.input.peek(syn::Token![=]) { m.value()?.parse::<LitStr>()?.value() } else { String::new() };
                other = Some(Mode::Nested(prefix));
            } else if m.path.is_ident("target") {
                other = Some(Mode::Target);
            } else if m.path.is_ident("skip") {
                other = Some(Mode::Skip);
            } else {
                return Err(m.error("expected key, label, show, with, nested, target or skip"));
            }
            Ok(())
        })?;
    }
    Ok(other.unwrap_or(Mode::Value { key, label, show }))
}

/// `#[derive(Merge3)]`: see the crate docs.
#[proc_macro_derive(Merge3, attributes(merge))]
pub fn derive_merge3(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(&input) {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

fn expand(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let ty = &input.ident;
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new(Span::call_site(), "Merge3 is derived for a struct with named fields"));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(syn::Error::new(Span::call_site(), "Merge3 is derived for a struct with named fields"));
    };
    let mut inits = Vec::new();
    for field in &named.named {
        let Some(ident) = &field.ident else { continue };
        let name = ident.to_string();
        let init = match mode(field, &name)? {
            Mode::Value { key, label, show } => {
                let show = match show {
                    Some(p) => quote!(#p),
                    None => quote!(crate::merge::fields::Shown::shown),
                };
                quote!(#ident: f.value(#key, #label, &a.#ident, &t.#ident, &s.#ident, #show))
            }
            Mode::With(p) => quote!(#ident: #p(f, &a.#ident, &t.#ident, &s.#ident)),
            Mode::Nested(prefix) => quote!(#ident: f.nested(#prefix, &a.#ident, &t.#ident, &s.#ident)),
            Mode::Target => quote!(#ident: ::core::clone::Clone::clone(&t.#ident)),
            Mode::Skip => quote!(#ident: ::core::default::Default::default()),
        };
        inits.push(init);
    }
    Ok(quote! {
        impl crate::merge::fields::Merge3 for #ty {
            fn merge3(f: &mut crate::merge::fields::Fields<'_, '_, '_>, a: &Self, t: &Self, s: &Self) -> Self {
                Self { #(#inits,)* }
            }
        }
    })
}
