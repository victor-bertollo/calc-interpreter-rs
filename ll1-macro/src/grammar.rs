use std::collections::{HashMap, HashSet};

use crate::consts::{END_OF_INPUT, EPSILON_IDENT, GRAMMAR_START};

#[derive(Debug, PartialEq)]
pub struct Production {
    lhs: String,
    rhs: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Grammar {
    nonterminals: HashSet<String>,
    productions: Vec<Production>,
}

type SymbolTable<'a> = HashMap<&'a str, HashSet<&'a str>>;
pub(crate) type Ll1Table<'a> = HashMap<(&'a str, &'a str), usize>;

pub(crate) struct FirstFollow<'a> {
    pub(crate) first: SymbolTable<'a>,
    pub(crate) follow: SymbolTable<'a>,
    nullable: HashSet<&'a str>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Ll1Conflict<'a> {
    pub(crate) nonterminal: &'a str,
    pub(crate) lookahead: &'a str,
    pub(crate) first_production: usize,
    pub(crate) second_production: usize,
}

impl Grammar {
    pub(crate) fn first_and_follow(&self) -> FirstFollow<'_> {
        let nullable = self.nullable_nonterminals();
        let first = self.first_table(&nullable);
        let follow = self.follow_table(&nullable, &first);

        FirstFollow {
            first,
            follow,
            nullable,
        }
    }

    pub(crate) fn build_ll1_table(&self) -> Result<Ll1Table<'_>, Ll1Conflict<'_>> {
        let tables = self.first_and_follow();
        let mut table = HashMap::new();

        for (index, production) in self.productions.iter().enumerate() {
            let nonterminal = production.lhs.as_str();
            let (mut lookaheads, rhs_nullable) =
                first_of_sequence(&production.rhs, &tables.nullable, &tables.first);

            if rhs_nullable && let Some(follow) = tables.follow.get(nonterminal) {
                lookaheads.extend(follow.iter().copied());
            }

            for lookahead in lookaheads {
                if let Some(first_production) = table.insert((nonterminal, lookahead), index) {
                    return Err(Ll1Conflict {
                        nonterminal,
                        lookahead,
                        first_production,
                        second_production: index,
                    });
                }
            }
        }

        Ok(table)
    }

    pub(crate) fn production_rhs(&self) -> impl Iterator<Item = &[String]> {
        self.productions
            .iter()
            .map(|production| production.rhs.as_slice())
    }

    fn nullable_nonterminals(&self) -> HashSet<&str> {
        let mut nullable = HashSet::new();

        loop {
            let previous_len = nullable.len();

            for production in &self.productions {
                if production
                    .rhs
                    .iter()
                    .all(|symbol| nullable.contains(symbol.as_str()))
                {
                    nullable.insert(production.lhs.as_str());
                }
            }

            if nullable.len() == previous_len {
                return nullable;
            }
        }
    }

    fn first_table<'a>(&'a self, nullable: &HashSet<&str>) -> SymbolTable<'a> {
        let mut first: SymbolTable<'_> = self
            .nonterminals
            .iter()
            .map(|symbol| (symbol.as_str(), HashSet::new()))
            .collect();

        loop {
            let mut changed = false;

            for production in &self.productions {
                let (terminals, _) = first_of_sequence(&production.rhs, nullable, &first);
                let entry = first.entry(production.lhs.as_str()).or_default();
                let previous_len = entry.len();

                entry.extend(terminals);
                changed |= entry.len() != previous_len;
            }

            if !changed {
                return first;
            }
        }
    }

    fn follow_table<'a>(
        &'a self,
        nullable: &HashSet<&str>,
        first: &SymbolTable<'a>,
    ) -> SymbolTable<'a> {
        let mut follow: SymbolTable<'_> = first
            .keys()
            .map(|&symbol| (symbol, HashSet::new()))
            .collect();

        follow
            .entry(GRAMMAR_START)
            .or_default()
            .insert(END_OF_INPUT);

        loop {
            let mut changed = false;

            for production in &self.productions {
                for (index, symbol) in production.rhs.iter().enumerate() {
                    if !self.nonterminals.contains(symbol) {
                        continue;
                    }

                    let suffix = &production.rhs[index + 1..];
                    let (mut terminals, suffix_nullable) =
                        first_of_sequence(suffix, nullable, first);

                    if suffix_nullable && let Some(lhs_follow) = follow.get(production.lhs.as_str())
                    {
                        terminals.extend(lhs_follow.iter().copied());
                    }

                    let entry = follow.entry(symbol.as_str()).or_default();
                    let previous_len = entry.len();

                    entry.extend(terminals);
                    changed |= entry.len() != previous_len;
                }
            }

            if !changed {
                return follow;
            }
        }
    }
}

fn first_of_sequence<'a>(
    sequence: &'a [String],
    nullable: &HashSet<&str>,
    first: &SymbolTable<'a>,
) -> (HashSet<&'a str>, bool) {
    let mut terminals = HashSet::new();

    for symbol in sequence {
        let symbol = symbol.as_str();

        if let Some(symbol_first) = first.get(symbol) {
            terminals.extend(symbol_first.iter().copied());
        } else {
            terminals.insert(symbol);
        }

        if !nullable.contains(symbol) {
            return (terminals, false);
        }
    }

    (terminals, true)
}

#[derive(Debug, PartialEq)]
pub enum GrammarParsingError {
    ProductionParsing,
    UnexpectedEOF(usize),
    UnexpectedNonterminalStart(usize),
    GrammarStartNotFound,
    UndefinedNonterminal(String),
}

pub(crate) fn parse_grammar(source: &str) -> Result<Grammar, GrammarParsingError> {
    let mut grammar_start_found = false;
    let mut nonterminals = HashSet::new();
    let mut productions = Vec::new();

    for line in source.lines() {
        if line.trim().is_empty() {
            continue;
        }

        let Some((mut lhs, mut parts)) = line.split_once("::=") else {
            return Err(GrammarParsingError::ProductionParsing);
        };

        (lhs, parts) = (lhs.trim(), parts.trim());
        nonterminals.insert(lhs.to_owned());

        for mut rhs in parts.split("|") {
            rhs = rhs.trim();

            if rhs == EPSILON_IDENT {
                productions.push(Production {
                    lhs: lhs.to_owned(),
                    rhs: vec![],
                });
                continue;
            }

            let mut rhs_parts = Vec::new();
            let mut chars = rhs.char_indices().peekable();

            while let Some((start, ch)) = chars.next() {
                if ch.is_whitespace() {
                    continue;
                }

                match ch {
                    '<' => loop {
                        let Some((_, next_ch)) = chars.next() else {
                            return Err(GrammarParsingError::UnexpectedEOF(start));
                        };

                        if next_ch == '>' {
                            break;
                        }
                    },
                    '"' => loop {
                        let Some((_, next_ch)) = chars.next() else {
                            return Err(GrammarParsingError::UnexpectedEOF(start));
                        };

                        if next_ch == '"' {
                            break;
                        }
                    },
                    _ if ch.is_ascii_alphabetic() => {
                        while matches!(chars.peek(), Some((_, next)) if !(*next).is_whitespace()) {
                            if chars.next().is_none() {
                                return Err(GrammarParsingError::UnexpectedEOF(start));
                            }
                        }
                    }
                    _ => return Err(GrammarParsingError::UnexpectedNonterminalStart(start)),
                }

                let end = chars.peek().map_or(rhs.len(), |&(index, _)| index);
                let text = &rhs[start..end];

                rhs_parts.push(text.to_owned());
            }

            productions.push(Production {
                lhs: lhs.to_owned(),
                rhs: rhs_parts,
            });
        }

        if !grammar_start_found && lhs == GRAMMAR_START {
            grammar_start_found = true;
        }
    }

    if !grammar_start_found {
        return Err(GrammarParsingError::GrammarStartNotFound);
    }

    for production in &productions {
        for symbol in &production.rhs {
            if symbol.starts_with('<') && !nonterminals.contains(symbol) {
                return Err(GrammarParsingError::UndefinedNonterminal(symbol.clone()));
            }
        }
    }

    Ok(Grammar {
        nonterminals,
        productions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rule_with_epsilon() {
        let grammar =
            parse_grammar("<Program> ::= <Stmt> \";\" <Program> | Epsilon\n<Stmt> ::= Number")
                .unwrap();

        assert_eq!(grammar.productions.len(), 3);
        assert_eq!(
            grammar.productions[0],
            Production {
                lhs: "<Program>".to_owned(),
                rhs: vec![
                    "<Stmt>".to_owned(),
                    "\";\"".to_owned(),
                    "<Program>".to_owned()
                ]
            }
        );
        assert_eq!(
            grammar.productions[1],
            Production {
                lhs: "<Program>".to_owned(),
                rhs: vec![]
            }
        );
        assert_eq!(
            grammar.productions[2],
            Production {
                lhs: "<Stmt>".to_owned(),
                rhs: vec!["Number".to_owned()]
            }
        );
    }

    #[test]
    fn parse_calculator_grammar() {
        let source = include_str!("../../grammar/calc.bnf");
        let grammar = parse_grammar(source).unwrap();

        assert!(grammar.productions.contains(&Production {
            lhs: "<Primary>".to_owned(),
            rhs: vec!["Number".to_owned()],
        }));
        assert!(grammar.productions.contains(&Production {
            lhs: "<Primary>".to_owned(),
            rhs: vec!["Ident".to_owned(), "<CallTail>".to_owned()],
        }));
    }

    #[test]
    fn reject_rule_without_production_separator() {
        let result = parse_grammar("<Program> Epsilon").unwrap_err();

        assert_eq!(result, GrammarParsingError::ProductionParsing);
    }

    #[test]
    fn undefined_nonterminal() {
        let result = parse_grammar("<Program> ::= <Missing>").unwrap_err();

        assert_eq!(
            result,
            GrammarParsingError::UndefinedNonterminal("<Missing>".to_owned())
        );
    }

    #[test]
    fn first_and_follow_with_nullable_chain() {
        let source = r#"
<Program> ::= <A> <Tail> | <D> ";"
<A> ::= <B>
<B> ::= Number | Epsilon
<Tail> ::= <C>
<C> ::= ")" | Epsilon
<D> ::= Ident
"#;
        let grammar = parse_grammar(source).unwrap();
        let tables = grammar.first_and_follow();

        assert_eq!(
            tables.first["<Program>"],
            HashSet::from(["Number", "\")\"", "Ident"])
        );
        assert_eq!(tables.first["<A>"], HashSet::from(["Number"]));
        assert_eq!(tables.follow["<Program>"], HashSet::from(["$"]));
        assert_eq!(tables.follow["<B>"], HashSet::from(["\")\"", "$"]));
        assert_eq!(tables.follow["<C>"], HashSet::from(["$"]));
        assert_eq!(tables.follow["<D>"], HashSet::from(["\";\""]));
    }

    #[test]
    fn first_and_follow_of_calculator_call_tail() {
        let source = include_str!("../../grammar/calc.bnf");
        let grammar = parse_grammar(source).unwrap();
        let tables = grammar.first_and_follow();

        assert_eq!(tables.first["<CallTail>"], HashSet::from(["\"(\""]));
        assert_eq!(
            tables.follow["<CallTail>"],
            HashSet::from([
                "\")\"", "\"*\"", "\"+\"", "\",\"", "\"-\"", "\"/\"", "\";\""
            ])
        );
    }

    #[test]
    fn build_calculator_ll1_table() {
        let source = include_str!("../../grammar/calc.bnf");
        let grammar = parse_grammar(source).unwrap();
        let table = grammar.build_ll1_table().unwrap();

        assert_eq!(table.len(), 61);
        assert_eq!(
            grammar.productions[table[&("<CallTail>", "\"(\"")]].rhs,
            ["\"(\"", "<Args>", "\")\""]
        );
        assert!(
            grammar.productions[table[&("<CallTail>", "\";\"")]]
                .rhs
                .is_empty()
        );
        assert!(
            grammar.productions[table[&("<Program>", "$")]]
                .rhs
                .is_empty()
        );
        assert_eq!(table.get(&("<CallTail>", "Number")), None);
    }

    #[test]
    fn reject_first_first_conflict() {
        let grammar = parse_grammar(r#"<Program> ::= Number | Number "+""#).unwrap();
        let result = grammar.build_ll1_table().unwrap_err();

        assert_eq!(
            result,
            Ll1Conflict {
                nonterminal: "<Program>",
                lookahead: "Number",
                first_production: 0,
                second_production: 1,
            }
        );
    }

    #[test]
    fn reject_first_follow_conflict() {
        let source = "<Program> ::= <A> Number\n<A> ::= Number | Epsilon";
        let grammar = parse_grammar(source).unwrap();
        let result = grammar.build_ll1_table().unwrap_err();

        assert_eq!(
            result,
            Ll1Conflict {
                nonterminal: "<A>",
                lookahead: "Number",
                first_production: 1,
                second_production: 2,
            }
        );
    }
}
