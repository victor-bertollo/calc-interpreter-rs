use ll1_macro::ll1;
use with_builtin_macros::with_builtin;

const _: &str = include_str!("../grammar/calc.bnf");

with_builtin!(let $grammar = include_str_from_root!("grammar/calc.bnf") in {
    ll1!($grammar);
});
