use std::collections::{BTreeMap, BTreeSet};

fn recognized() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::Write;
        println!("recognized");
        std::io::stdout().flush().unwrap();
    }
}

// A rule contains a head and a sequence of symbol names.
// A symbol without a rule is a terminal. Each terminal matches one character.
pub type Rule = (String, Vec<String>);

pub struct Case {
    pub rules: Vec<Rule>,
    pub input: String,
}

fn case(rules: &[(&str, &[&str])], input: &str) -> Case {
    Case {
        rules: rules
            .iter()
            .map(|(head, rhs)| {
                (
                    head.to_string(),
                    rhs.iter().map(|s| s.to_string()).collect(),
                )
            })
            .collect(),
        input: input.to_string(),
    }
}

pub const CASES: &[&str] = &[
    "left",
    "indirect",
    "ambiguous",
    "reference-ambiguity",
    "empty",
    "nullable",
    "nullable-present",
    "empty-alternatives",
    "layout",
    "precedence",
    "invalid",
    "incomplete",
    "unicode-invalid",
    "dynamic",
    "associativity",
];

pub fn fixture(name: &str) -> Case {
    match name {
        "left" => case(&[("S", &["A"]), ("A", &["A", "a"]), ("A", &["a"])], "aaa"),
        "indirect" => case(&[("S", &["A"]), ("A", &["S", "a"]), ("A", &["a"])], "aaa"),
        "ambiguous" => case(&[("E", &["E", "+", "E"]), ("E", &["n"])], "n+n+n"),
        "reference-ambiguity" => case(&[("S", &["A"]), ("S", &["a"]), ("A", &["a"])], "a"),
        "empty" => case(&[("S", &[])], ""),
        "nullable" => case(&[("S", &["A", "b"]), ("A", &[]), ("A", &["a"])], "b"),
        "nullable-present" => case(&[("S", &["A", "b"]), ("A", &[]), ("A", &["a"])], "ab"),
        "empty-alternatives" => case(&[("S", &["A"]), ("S", &["B"]), ("A", &[]), ("B", &[])], ""),
        "layout" => case(
            &[
                ("E", &["n", "W", "+", "W", "n"]),
                ("W", &[" ", "W"]),
                ("W", &[]),
            ],
            "n + n",
        ),
        "precedence" => case(
            &[
                ("E", &["E", "+", "T"]),
                ("E", &["T"]),
                ("T", &["T", "*", "F"]),
                ("T", &["F"]),
                ("F", &["n"]),
            ],
            "n+n*n",
        ),
        "associativity" => case(
            &[("E", &["E", "+", "T"]), ("E", &["T"]), ("T", &["n"])],
            "n+n+n",
        ),
        "invalid" => case(&[("E", &["E", "+", "E"]), ("E", &["n"])], "n+?"),
        "incomplete" => case(&[("E", &["E", "+", "E"]), ("E", &["n"])], "n+"),
        "unicode-invalid" => case(&[("S", &["é", "n"])], "é?"),
        "cycle-empty" => case(
            &[("S", &["A"]), ("A", &["A", "A"]), ("A", &[]), ("A", &["a"])],
            "",
        ),
        "cycle-a" => case(
            &[("S", &["A"]), ("A", &["A", "A"]), ("A", &[]), ("A", &["a"])],
            "a",
        ),
        "dynamic" => {
            let text = std::env::var("PROBE_LITERAL").unwrap_or_else(|_| "λx".into());
            Case {
                rules: vec![("S".into(), text.chars().map(|c| c.to_string()).collect())],
                input: text,
            }
        }
        _ => panic!("Unknown case: {name}"),
    }
}

fn symbols(rules: &[Rule]) -> (BTreeSet<String>, BTreeSet<String>) {
    let heads: BTreeSet<_> = rules.iter().map(|(h, _)| h.clone()).collect();
    let terminals = rules
        .iter()
        .flat_map(|(_, rhs)| rhs.iter())
        .filter(|s| !heads.contains(*s))
        .cloned()
        .collect();
    (heads, terminals)
}

fn node(rule: usize, children: &[String]) -> String {
    format!("r{rule}({})", children.join(","))
}

pub fn earlgrey_probe(case: &Case) -> Result<Vec<String>, String> {
    use earlgrey::{EarleyForest, EarleyParser, GrammarBuilder};
    let (heads, terminals) = symbols(&case.rules);
    let mut builder = GrammarBuilder::default();
    for head in heads {
        builder = builder.nonterm(&head);
    }
    for terminal in terminals {
        let text = terminal.clone();
        builder = builder.terminal(&terminal, move |s| s == text);
    }
    for (head, rhs) in &case.rules {
        builder = builder.rule(head, &rhs.iter().map(String::as_str).collect::<Vec<_>>());
    }
    let grammar = builder.into_grammar(&case.rules[0].0)?;
    let mut forest = EarleyForest::new(|_, text| format!("{text:?}"));
    for (index, rule) in grammar.rules.iter().enumerate() {
        forest.action(&rule.to_string(), move |children| node(index, &children));
    }
    let tokens = case.input.chars().map(|c| c.to_string());
    let trees = EarleyParser::new(grammar).parse(tokens)?;
    recognized();
    forest.eval_all(&trees)
}

pub fn omnitool_probe(case: &Case) -> Result<Vec<String>, String> {
    use cfg::earley::Grammar;
    use earley_omnitool::forest::bocage::order::NullOrder;
    use earley_omnitool::forest::bocage::traverse::{LeafHandle, NullingHandle, SumHandle};
    use earley_omnitool::forest::Bocage;
    use earley_omnitool::grammar::InternalGrammar;
    use earley_omnitool::recognizer::Recognizer;

    let (heads, terminals) = symbols(&case.rules);
    let mut grammar = Grammar::new();
    let mut ids = BTreeMap::new();
    for name in heads.iter().chain(terminals.iter()) {
        let id: cfg::Symbol = grammar.sym();
        ids.insert(name.clone(), id);
    }
    for (head, rhs) in &case.rules {
        grammar
            .rule(ids[head])
            .rhs(rhs.iter().map(|s| ids[s]).collect::<Vec<_>>());
    }
    grammar.set_start(ids[&case.rules[0].0]);
    let internal = InternalGrammar::from_grammar(&grammar);
    let mut rec = Recognizer::new(&internal, Bocage::new(&internal));
    for (index, (byte, c)) in case.input.char_indices().enumerate() {
        rec.begin_earleme();
        if let Some(id) = ids
            .get(&c.to_string())
            .filter(|_| terminals.contains(&c.to_string()))
        {
            rec.scan(*id, index as u32);
        }
        if !rec.end_earleme() {
            return Err(format!(
                "adapter: source=probe://input character={index} byte={byte} earleme={}",
                rec.earleme()
            ));
        }
    }
    if !rec.is_finished() {
        return Err(format!(
            "adapter: source=probe://input EOF character={} byte={} earleme={}",
            case.input.chars().count(),
            case.input.len(),
            rec.earleme()
        ));
    }
    recognized();
    let root = rec.finished_node().unwrap();
    rec.forest.mark_alive(root, NullOrder::new());
    let mut traversal = rec.forest.traverse();
    let chars: Vec<_> = case.input.chars().collect();
    let mut evaluated: Vec<Vec<String>> = Vec::new();
    while let Some(mut item) = traversal.next_node() {
        let mut values = Vec::new();
        match &mut item.item {
            SumHandle(products) => {
                while let Some(product) = products.next_product() {
                    let mut combinations = vec![Vec::new()];
                    for &(_, index) in product.factors {
                        let mut next = Vec::new();
                        for prefix in combinations {
                            for value in &evaluated[index as usize] {
                                let mut children = prefix.clone();
                                children.push(value.clone());
                                next.push(children);
                            }
                        }
                        combinations = next;
                    }
                    for children in combinations {
                        values.push(node(product.action as usize, &children));
                    }
                }
            }
            NullingHandle => {
                let name = ids.iter().find(|(_, id)| **id == item.symbol).unwrap().0;
                values.push(format!("null({name})"));
            }
            LeafHandle(index) => values.push(format!("{:?}", chars[*index as usize].to_string())),
        }
        item.set_evaluation_result(evaluated.len() as u32);
        evaluated.push(values);
    }
    evaluated.pop().ok_or_else(|| "No forest value".into())
}

pub fn run(candidate: &str, name: &str) -> Result<Vec<String>, String> {
    let case = fixture(name);
    let mut trees = match candidate {
        "earlgrey" => earlgrey_probe(&case),
        "omnitool" => omnitool_probe(&case),
        _ => panic!("Unknown candidate: {candidate}"),
    }?;
    trees.sort();
    Ok(trees)
}

// Result codes: 0 means rejection. A positive value is the tree count.
// Code 0xffff means an invalid argument.
#[no_mangle]
pub extern "C" fn probe_case(candidate: u32, case_id: u32) -> u32 {
    let candidate = match candidate {
        0 => "earlgrey",
        1 => "omnitool",
        _ => return 0xffff,
    };
    let name = match case_id {
        0 => "left",
        1 => "ambiguous",
        2 => "empty",
        3 => "invalid",
        4 => "precedence",
        5 => "empty-alternatives",
        6 => "associativity",
        _ => return 0xffff,
    };
    run(candidate, name)
        .map(|trees| trees.len() as u32)
        .unwrap_or(0)
}

// Construct a grammar from a character supplied by the Wasm host.
// Bit 0 means Earlgrey passed. Bit 1 means Omnitool passed.
#[no_mangle]
pub extern "C" fn probe_runtime_literal(codepoint: u32) -> u32 {
    let Some(c) = char::from_u32(codepoint) else {
        return 0;
    };
    let text = c.to_string();
    let case = Case {
        rules: vec![("S".into(), vec![text.clone()])],
        input: text,
    };
    let first = earlgrey_probe(&case).is_ok() as u32;
    let second = omnitool_probe(&case).is_ok() as u32;
    first | (second << 1)
}

// Count distinct trees to diagnose duplicate enumeration. Keep the raw count separate.
#[no_mangle]
pub extern "C" fn probe_ambiguous_distinct(candidate: u32) -> u32 {
    let candidate = match candidate {
        0 => "earlgrey",
        1 => "omnitool",
        _ => return 0xffff,
    };
    run(candidate, "ambiguous")
        .map(|trees| trees.into_iter().collect::<BTreeSet<_>>().len() as u32)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left_recursion_and_tree_alternatives(candidate: &str) {
        assert_eq!(
            run(candidate, "left").unwrap(),
            ["r0(r1(r1(r2(\"a\"),\"a\"),\"a\"))"]
        );
        assert_eq!(run(candidate, "indirect").unwrap().len(), 1);
        assert_eq!(
            run(candidate, "ambiguous").unwrap(),
            [
                "r0(r0(r1(\"n\"),\"+\",r1(\"n\")),\"+\",r1(\"n\"))",
                "r0(r1(\"n\"),\"+\",r0(r1(\"n\"),\"+\",r1(\"n\")))",
            ]
        );
        assert_eq!(
            run(candidate, "reference-ambiguity").unwrap(),
            ["r0(r2(\"a\"))", "r1(\"a\")"]
        );
        assert_eq!(
            run(candidate, "associativity").unwrap(),
            ["r0(r0(r1(r2(\"n\")),\"+\",r2(\"n\")),\"+\",r2(\"n\"))"]
        );
        assert_eq!(
            run(candidate, "precedence").unwrap(),
            ["r0(r1(r3(r4(\"n\"))),\"+\",r2(r3(r4(\"n\")),\"*\",r4(\"n\")))"]
        );
    }

    fn empty_layout_and_runtime_data(candidate: &str) {
        for name in [
            "empty",
            "nullable",
            "nullable-present",
            "layout",
            "precedence",
            "dynamic",
        ] {
            assert_eq!(run(candidate, name).unwrap().len(), 1, "{candidate}/{name}");
        }
        for name in ["invalid", "incomplete", "unicode-invalid"] {
            assert!(run(candidate, name).is_err(), "{candidate}/{name}");
        }
    }

    #[test]
    fn earlgrey_trees() {
        left_recursion_and_tree_alternatives("earlgrey");
    }
    #[test]
    fn omnitool_trees() {
        left_recursion_and_tree_alternatives("omnitool");
    }
    #[test]
    fn earlgrey_empty_layout_dynamic() {
        empty_layout_and_runtime_data("earlgrey");
    }
    #[test]
    fn omnitool_empty_layout_dynamic() {
        empty_layout_and_runtime_data("omnitool");
    }
}
