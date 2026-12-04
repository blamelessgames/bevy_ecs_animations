use proc_macro::TokenStream;
use quote::{ToTokens, quote};
use syn::{
    Data, DeriveInput, FnArg, GenericArgument, GenericParam, ItemFn, Meta, PatType, PathArguments,
    Signature, Token, Type, TypePath, TypeReference, TypeTuple, parse_macro_input,
    punctuated::Punctuated,
};

fn crate_path() -> syn::Path {
    match proc_macro_crate::crate_name("bevy_ecs_animations") {
        Ok(proc_macro_crate::FoundCrate::Itself) | Err(_) => {
            syn::parse_quote!(::bevy_ecs_animations)
        }
        Ok(proc_macro_crate::FoundCrate::Name(name)) => {
            let ident = syn::Ident::new(&name, proc_macro::Span::call_site().into());
            syn::parse_quote!(::#ident)
        }
    }
}

#[deprecated(
    since = "0.20.4",
    note = "use `#[derive(Animation)]` and `App::register_animation` instead; will be removed in 0.21.0"
)]
#[proc_macro_attribute]
pub fn animation(attr: TokenStream, item: TokenStream) -> TokenStream {
    let args = parse_macro_input!(
        attr with Punctuated::<Meta, Token![,]>::parse_terminated
    );

    let mut config = None;
    let mut schedule = None;

    for arg in args {
        match arg {
            Meta::NameValue(nv) if nv.path.is_ident("config") => {
                if config.is_some() {
                    return syn::Error::new_spanned(nv.path, "Duplicate `config` argument")
                        .to_compile_error()
                        .into();
                }
                config = Some(nv.value);
            }
            Meta::NameValue(nv) if nv.path.is_ident("schedule") => {
                if schedule.is_some() {
                    return syn::Error::new_spanned(nv.path, "Duplicate `schedule` argument")
                        .to_compile_error()
                        .into();
                }
                schedule = Some(nv.value);
            }
            other => {
                return syn::Error::new_spanned(
                    other,
                    "Expected `config = <expression>` or `schedule = <expression>`",
                )
                .to_compile_error()
                .into();
            }
        }
    }

    let root = crate_path();

    let config = config.unwrap_or_else(|| {
        syn::parse_quote! {
            #root::__macro_exports::forever()
        }
    });

    let schedule = schedule.unwrap_or_else(|| {
        syn::parse_quote! {
            #root::__macro_exports::Update
        }
    });

    let input_fn = parse_macro_input!(item as ItemFn);

    let anim_type = match extract_animation_type(&input_fn.sig) {
        Ok(t) => t,
        Err(e) => return e.to_compile_error().into(),
    };

    let fn_name = &input_fn.sig.ident;
    let (impl_generics, _, where_clause) = input_fn.sig.generics.split_for_impl();
    let fn_generic_args: Vec<_> = input_fn
        .sig
        .generics
        .params
        .iter()
        .filter_map(|param| match param {
            GenericParam::Type(tp) => Some(&tp.ident),
            GenericParam::Const(cp) => Some(&cp.ident),
            GenericParam::Lifetime(_) => None,
        })
        .collect();
    let fn_expr = if fn_generic_args.is_empty() {
        quote!(#fn_name)
    } else {
        quote!(#fn_name::<#(#fn_generic_args),*>)
    };

    let expanded = quote! {
        #input_fn

        impl #impl_generics #root::__macro_exports::Animation for #anim_type #where_clause {
            #[allow(deprecated)]
            fn system() -> (
                impl #root::__macro_exports::ScheduleLabel,
                #root::__macro_exports::TickSystemConfigs,
            ) {
                (
                    #schedule,
                    #root::__macro_exports::IntoScheduleConfigs::into_configs(#fn_expr),
                )
            }

            fn configuration(
                &self,
            ) -> impl ::core::convert::Into<#root::__macro_exports::AnimationConfiguration> {
                #config
            }
        }
    };

    expanded.into()
}

#[proc_macro_derive(Animation, attributes(animation))]
pub fn derive_animation(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match &input.data {
        Data::Struct(_) | Data::Enum(_) => {}
        Data::Union(u) => {
            return syn::Error::new_spanned(
                u.union_token,
                "`#[derive(Animation)]` only supports structs and enums",
            )
            .to_compile_error()
            .into();
        }
    }

    let mut config = None;

    for attr in &input.attrs {
        if !attr.path().is_ident("animation") {
            continue;
        }

        let args = match attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) {
            Ok(args) => args,
            Err(err) => return err.to_compile_error().into(),
        };

        for arg in args {
            match arg {
                Meta::NameValue(nv) if nv.path.is_ident("config") => {
                    if config.is_some() {
                        return syn::Error::new_spanned(nv.path, "Duplicate `config` argument")
                            .to_compile_error()
                            .into();
                    }
                    config = Some(nv.value);
                }
                other => {
                    return syn::Error::new_spanned(other, "Expected `config = <expression>`")
                        .to_compile_error()
                        .into();
                }
            }
        }
    }

    let root = crate_path();

    let config = config.unwrap_or_else(|| {
        syn::parse_quote! {
            #root::__macro_exports::forever()
        }
    });

    let ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let expanded = quote! {
        impl #impl_generics #root::__macro_exports::Animation for #ident #ty_generics #where_clause {
            fn configuration(
                &self,
            ) -> impl ::core::convert::Into<#root::__macro_exports::AnimationConfiguration> {
                #config
            }
        }
    };

    expanded.into()
}

fn extract_animation_type(sig: &Signature) -> syn::Result<&Type> {
    let mut found: Option<(&Type, String)> = None;

    for arg in &sig.inputs {
        if let FnArg::Typed(PatType { ty, .. }) = arg {
            collect_tick_types(ty, false, &mut found)?;
        }
    }

    found.map(|(ty, _)| ty).ok_or_else(|| {
        syn::Error::new_spanned(
            sig,
            "No parameter containing `&Tick<A>` or `&PersistentTick<A>` found. Expected \
                 something like Single<(&mut Transform, &Tick<MyAnimation>)> or \
                 Query<&PersistentTick<MyAnimation>>",
        )
    })
}

fn collect_tick_types<'a>(
    ty: &'a Type,
    in_ref: bool,
    found: &mut Option<(&'a Type, String)>,
) -> syn::Result<()> {
    match ty {
        // Only immutable `&Tick<T>` / `&PersistentTick<T>` references count
        Type::Reference(TypeReference {
            elem,
            mutability: None,
            ..
        }) => collect_tick_types(elem, true, found),

        Type::Reference(TypeReference {
            elem,
            mutability: Some(_),
            ..
        }) => collect_tick_types(elem, false, found),

        Type::Paren(paren) => collect_tick_types(&paren.elem, in_ref, found),
        Type::Group(group) => collect_tick_types(&group.elem, in_ref, found),

        Type::Path(TypePath {
            qself: None,
            path,
            attrs: _,
        }) => {
            let Some(last) = path.segments.last() else {
                return Ok(());
            };

            // Ignore exclusion filters like `Without<Tick<Other>>`
            if last.ident == "Without" {
                return Ok(());
            }

            // Found a tick component behind an immutable reference
            if in_ref
                && (last.ident == "Tick" || last.ident == "PersistentTick")
                && let PathArguments::AngleBracketed(args) = &last.arguments
                && args.args.len() == 1
                && let Some(GenericArgument::Type(t)) = args.args.first()
            {
                let key = t.to_token_stream().to_string();
                if let Some((_, existing_key)) = found {
                    if *existing_key != key {
                        return Err(syn::Error::new_spanned(
                            t,
                            format!(
                                "Multiple animation tick types found (`{existing_key}` and \
                                 `{key}`); `#[animation]` supports one animation type per function"
                            ),
                        ));
                    }
                } else {
                    *found = Some((t, key));
                }
                return Ok(());
            }

            // Recurse into generic parameters (Single<...>, Query<...>, Option<...>, etc.)
            for seg in &path.segments {
                if let PathArguments::AngleBracketed(ab) = &seg.arguments {
                    for arg in &ab.args {
                        if let GenericArgument::Type(inner) = arg {
                            collect_tick_types(inner, false, found)?;
                        }
                    }
                }
            }
            Ok(())
        }

        Type::Tuple(TypeTuple { elems, .. }) => {
            for elem in elems {
                collect_tick_types(elem, in_ref, found)?;
            }
            Ok(())
        }

        _ => Ok(()),
    }
}
