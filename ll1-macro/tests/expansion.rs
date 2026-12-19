use ll1_macro::ll1;

ll1!(r#"<Program> ::= Number ";" | Epsilon"#);

#[test]
fn expands_calculator_rule() {
    let number = lookup("<Program>", "Number").unwrap();
    let epsilon = lookup("<Program>", "$").unwrap();

    assert_eq!(PRODUCTIONS[number], ["Number", r#"";""#]);
    assert!(PRODUCTIONS[epsilon].is_empty());
}
