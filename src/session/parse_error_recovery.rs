//! Inspect and rewrite UPTR error trees. Reference: ParseErrorRecovery.java.

use super::concrete::{parts, tree_application};
use super::*;
use crate::standard_native::ParseErrorRecovery;
use std::collections::{HashMap, HashSet};

type TreeIdentity = (*const crate::entries::Elements, *const crate::VecMap<Value>);

fn tree_identity(tree: &Value) -> TreeIdentity {
    let Value::Data {
        fields, keywords, ..
    } = tree
    else {
        unreachable!("Only branch trees have an identity key.");
    };
    (&**fields, &**keywords)
}

fn alternatives(tree: &Value) -> Option<&[Value]> {
    let [Value::Set(values)] = parts(tree, "Tree", "amb")? else {
        return None;
    };
    Some(values)
}

#[derive(Clone, Copy)]
enum Rewrite {
    Disambiguate { allow_ambiguity: bool },
    Prune(i32),
}

enum Task<'a> {
    Visit(&'a Value, Rewrite),
    Finish(&'a Value, Rewrite, usize),
}

#[derive(Clone)]
struct Rewritten {
    value: Value,
    skipped: Option<i32>,
    changed: bool,
}

impl Rewritten {
    fn unchanged(value: &Value, skipped: Option<i32>) -> Self {
        Self {
            value: value.clone(),
            skipped,
            changed: false,
        }
    }
}

impl Evaluator<'_> {
    pub(super) fn parse_error_recovery(
        &self,
        operation: ParseErrorRecovery,
        tree: &Value,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let value = match operation {
            ParseErrorRecovery::HasErrors => {
                Value::Boolean(!self.collect_parse_errors(tree, true, span)?.is_empty())
            }
            ParseErrorRecovery::FindErrors => {
                Value::List(self.collect_parse_errors(tree, false, span)?.into())
            }
            ParseErrorRecovery::Disambiguate => {
                let argument = self.lookup_variable("allowAmbiguity".into()).unwrap();
                let Value::Boolean(allow_ambiguity) = argument.value else {
                    unreachable!("The keyword parameter has type bool.");
                };
                self.rewrite_error_tree(tree, Rewrite::Disambiguate { allow_ambiguity }, span)?
            }
            ParseErrorRecovery::Prune => {
                let argument = self.lookup_variable("maxDepth".into()).unwrap();
                let Value::Integer(depth) = &argument.value else {
                    unreachable!("The keyword parameter has type int.");
                };
                let depth = depth.to_i32().ok_or_else(|| {
                    self.runtime_error(
                        span,
                        "Java",
                        "BigInteger out of int range",
                        vec![
                            Value::String("ArithmeticException".into()),
                            Value::String("BigInteger out of int range".into()),
                        ],
                    )
                })?;
                self.rewrite_error_tree(tree, Rewrite::Prune(depth), span)?
            }
        };
        Ok(TypedValue::plain(value))
    }

    fn collect_parse_errors(
        &self,
        tree: &Value,
        first_only: bool,
        span: Span,
    ) -> Result<Vec<Value>, ExecutionError> {
        let mut pending = vec![tree];
        let mut seen = HashSet::new();
        let mut errors = Vec::new();
        while let Some(tree) = pending.pop() {
            self.check(span)?;
            if let Some((production, children)) = tree_application(tree) {
                if !seen.insert(tree_identity(tree)) {
                    continue;
                }
                if parts(production, "Production", "error").is_some() {
                    if first_only {
                        return Ok(vec![tree.clone()]);
                    }
                    self.insert_distinct_error_tree(&mut errors, tree, span)?;
                }
                pending.extend(children.iter().rev());
            } else if let Some(alternatives) = alternatives(tree) {
                if seen.insert(tree_identity(tree)) {
                    pending.extend(alternatives.iter().rev());
                }
            }
        }
        Ok(errors)
    }

    fn insert_distinct_error_tree(
        &self,
        values: &mut Vec<Value>,
        tree: &Value,
        span: Span,
    ) -> Result<(), ExecutionError> {
        for value in values.iter() {
            self.check(span)?;
            if value
                .equal(tree)
                .map_err(|message| self.semantic(message, span))?
            {
                return Ok(());
            }
        }
        values.push(tree.clone());
        Ok(())
    }

    fn rewrite_error_tree(
        &self,
        tree: &Value,
        rewrite: Rewrite,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let mut pending = vec![Task::Visit(tree, rewrite)];
        let mut results = Vec::new();
        let mut seen: HashMap<TreeIdentity, Rewritten> = HashMap::new();
        while let Some(task) = pending.pop() {
            self.check(span)?;
            match task {
                Task::Visit(tree, rewrite) => {
                    let (children, child_rewrite) = if let Some((production, children)) =
                        tree_application(tree)
                    {
                        if matches!(rewrite, Rewrite::Disambiguate { .. })
                            && parts(production, "Production", "skipped").is_some()
                        {
                            results.push(Rewritten::unchanged(tree, Some(children.len() as i32)));
                            continue;
                        }
                        (children, rewrite)
                    } else if let Some(trees) = alternatives(tree) {
                        match rewrite {
                            Rewrite::Prune(0) => (&trees[..trees.len().min(1)], rewrite),
                            Rewrite::Prune(depth) => (trees, Rewrite::Prune(depth.wrapping_sub(1))),
                            Rewrite::Disambiguate { .. } => (trees, rewrite),
                        }
                    } else {
                        results.push(Rewritten::unchanged(tree, None));
                        continue;
                    };
                    if let Some(result) = seen.get(&tree_identity(tree)) {
                        results.push(result.clone());
                        continue;
                    }
                    pending.push(Task::Finish(tree, rewrite, children.len()));
                    pending.extend(
                        children
                            .iter()
                            .rev()
                            .map(|tree| Task::Visit(tree, child_rewrite)),
                    );
                }
                Task::Finish(tree, rewrite, count) => {
                    let children = results.split_off(results.len() - count);
                    let result = if tree_application(tree).is_some() {
                        self.rebuild_recovery_application(tree, children)
                    } else {
                        self.rebuild_recovery_ambiguity(tree, rewrite, children, span)?
                    };
                    seen.insert(tree_identity(tree), result.clone());
                    results.push(result);
                }
            }
        }
        Ok(results.pop().unwrap().value)
    }

    fn rebuild_recovery_application(&self, tree: &Value, children: Vec<Rewritten>) -> Rewritten {
        let skipped = children
            .iter()
            .filter_map(|child| child.skipped)
            .reduce(i32::wrapping_add);
        let changed = children.iter().any(|child| child.changed);
        let mut value = tree.clone();
        if changed {
            let Value::Data { fields, .. } = &mut value else {
                unreachable!("An application has data fields.");
            };
            fields[1] = Value::List(children.into_iter().map(|child| child.value).collect());
        }
        Rewritten {
            value,
            skipped,
            changed,
        }
    }

    fn rebuild_recovery_ambiguity(
        &self,
        tree: &Value,
        rewrite: Rewrite,
        mut children: Vec<Rewritten>,
        span: Span,
    ) -> Result<Rewritten, ExecutionError> {
        if children.is_empty() {
            let class = match rewrite {
                Rewrite::Prune(0) => "NoSuchElementException",
                Rewrite::Prune(_) => return Ok(Rewritten::unchanged(tree, None)),
                Rewrite::Disambiguate { .. } => "NullPointerException",
            };
            return Err(self.runtime_error(
                span,
                "Java",
                "The ambiguity has no alternatives.",
                vec![Value::String(class.into()), Value::String(String::new())],
            ));
        }
        if matches!(rewrite, Rewrite::Prune(0)) {
            let mut first = children.pop().unwrap();
            first.changed = true;
            return Ok(first);
        }
        let mut remaining = Vec::new();
        match rewrite {
            Rewrite::Disambiguate { allow_ambiguity } => {
                let clean_count = children
                    .iter()
                    .filter(|child| child.skipped.is_none())
                    .count();
                if clean_count == 0 {
                    let mut best = children
                        .into_iter()
                        .min_by_key(|child| child.skipped)
                        .unwrap();
                    best.changed = true;
                    return Ok(best);
                }
                for child in children.iter().filter(|child| child.skipped.is_none()) {
                    self.insert_distinct_error_tree(&mut remaining, &child.value, span)?;
                }
                if clean_count > 1 && !allow_ambiguity {
                    return Err(self.recovery_ambiguity_error(&remaining[0], span)?);
                }
                if remaining.len() == children.len() {
                    return Ok(Rewritten::unchanged(tree, None));
                }
            }
            Rewrite::Prune(_) => {
                if !children.iter().any(|child| child.changed) {
                    return Ok(Rewritten::unchanged(tree, None));
                }
                for child in &children {
                    self.insert_distinct_error_tree(&mut remaining, &child.value, span)?;
                }
            }
        }
        let mut value = if remaining.len() == 1 {
            remaining.pop().unwrap()
        } else {
            Value::Data {
                datatype: "Tree".into(),
                constructor: "amb".into(),
                fields: vec![Value::Set(remaining.into())].into(),
                arguments: Default::default(),
                keywords: BTreeMap::new().into(),
                declaration: None,
            }
        };
        if matches!(rewrite, Rewrite::Prune(_)) {
            if let (
                Value::Data {
                    keywords: original, ..
                },
                Value::Data { keywords, .. },
            ) = (tree, &mut value)
            {
                if let Some(src) = original.get("src") {
                    keywords.insert("src".into(), src.clone());
                }
            }
        }
        Ok(Rewritten {
            value,
            skipped: None,
            changed: true,
        })
    }

    fn recovery_ambiguity_error(
        &self,
        tree: &Value,
        span: Span,
    ) -> Result<ExecutionError, ExecutionError> {
        let mut pending = vec![tree];
        let mut prefix = Vec::new();
        let mut suffix = "";
        while let Some(tree) = pending.pop() {
            self.check(span)?;
            if let Some((_, children)) = tree_application(tree) {
                pending.extend(children.iter().rev());
            } else if let Some(trees) = alternatives(tree) {
                if let Some(alt) = trees
                    .iter()
                    .find(|tree| parts(tree, "Tree", "cycle").is_none())
                {
                    pending.push(alt);
                }
            } else if let Some([Value::Integer(code)]) = parts(tree, "Tree", "char") {
                if let Some(ch) = code.to_u32().and_then(char::from_u32) {
                    let mut buffer = [0; 2];
                    let units = ch.encode_utf16(&mut buffer);
                    // LimitedResultWriter truncates before the last unit of the limit.
                    if prefix.len() + units.len() >= 100 {
                        let written = prefix.len() + units.len() - 100;
                        prefix.extend_from_slice(&units[..written]);
                        suffix = "...";
                        break;
                    }
                    prefix.extend_from_slice(units);
                }
            }
        }
        let prefix = String::from_utf16_lossy(&prefix);
        let message = format!("Ambiguous code (internal error), {prefix}{suffix}");
        Ok(self.runtime_error(
            span,
            "Java",
            message.clone(),
            vec![Value::String("Ambiguous".into()), Value::String(message)],
        ))
    }
}
