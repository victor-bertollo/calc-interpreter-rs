use quote::quote;

use crate::grammar::parse_grammar;

mod consts;
mod grammar;

#[proc_macro]
pub fn ll1(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let literals = syn::parse_macro_input!(input as syn::LitStr);
    let source = literals.value();

    let grammar = match parse_grammar(&source) {
        Ok(grammar) => grammar,
        Err(error) => {
            return syn::Error::new(literals.span(), format!("grammar error: {error:?}"))
                .to_compile_error()
                .into();
        }
    };

    let table = match grammar.build_ll1_table() {
        Ok(table) => table,
        Err(error) => {
            return syn::Error::new(literals.span(), format!("ll1 table error: {error:?}"))
                .to_compile_error()
                .into();
        }
    };

    let mut entries: Vec<_> = table.into_iter().collect();
    entries.sort_by_key(|&(key, _)| key);
    let arms = entries
        .into_iter()
        .map(|((nonterminal, lookahead), index)| {
            quote! {
                (#nonterminal, #lookahead) => Some(#index)
            }
        });
    let productions = grammar.production_rhs().map(|rhs| {
        let symbols = rhs.iter().map(String::as_str);
        quote! { &[#(#symbols),*] }
    });

    quote! {
        pub(crate) const PRODUCTIONS: &[&[&str]] = &[#(#productions),*];

        pub(crate) fn lookup(nonterminal: &str, lookahead: &str) -> Option<usize> {
            match (nonterminal, lookahead) {
                #(#arms,)*
                _ => None,
            }
        }
    }
    .into()
}
