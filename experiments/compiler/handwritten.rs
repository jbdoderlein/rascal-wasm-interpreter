//! Experiment: handwritten Rust in the form that a compiler would generate.
use super::*;
use crate::location::LocationNative;
use std::sync::LazyLock;

pub(crate) type CompiledFn =
    for<'a, 'b> fn(&'a mut Evaluator<'b>, &Function, &[TypedValue]) -> CompiledResult;
type CompiledResult = Result<Option<TypedValue>, ExecutionError>;

macro_rules! names {
    ($($id:ident = $text:literal;)*) => {$(static $id: LazyLock<Ident> = LazyLock::new(|| $text.into());)*};
}
names! {
    GET_LOC = "getLoc"; CURRENT = "currentLubScope"; PER_LUB = "definesPerLubScope";
    LUB_PER_LUB = "lubDefinesPerLubScope"; DEFINES = "defines"; SCOPES = "scopes";
    PHYSICAL = "logical2physical"; CONFIG = "config"; ACTIVE = "activeTriggers";
    TRIG_CALC = "triggersCalculator"; TRIG_REQ = "triggersRequirement"; CALCULATORS = "calculators";
    REQUIREMENTS = "requirements"; DEF2USES = "def2uses"; DEFINED_BY = "definedBy"; FACTS = "facts";
    OPEN_USES = "openUses"; ADD_FACT = "addFact"; EVAL_CALC = "evalOrScheduleCalc";
    EVAL_REQ = "evalOrScheduleReq"; OVERLOADED = "overloadedAType"; INSTANTIATE = "instantiate";
    DEFINITIONS = "definitions"; S = "s";
}

pub(crate) fn find(name: Option<&Ident>, source: &str) -> Option<CompiledFn> {
    if std::env::var_os("NO_COMPILED").is_some() {
        return None;
    }
    let ends = |suffix| source.ends_with(suffix);
    Some(match name?.as_str() {
        "fib" if ends("Kernels.rsc") => fib,
        "visitsum" if ends("Kernels.rsc") => visitsum,
        "collector_isAlreadyDefined" if ends("Collector.rsc") => is_already_defined,
        "fireTrigger" if ends("Solver.rsc") => fire_trigger,
        _ => return None,
    })
}

fn fib(e: &mut Evaluator, f: &Function, args: &[TypedValue]) -> CompiledResult {
    let [TypedValue { value: Value::Integer(n), .. }] = args else {
        return Ok(None);
    };
    let result = fib_direct(e, n, f.body.span())?;
    Ok(Some(TypedValue { value: Value::Integer(result), ty: Type::Int }))
}
fn fib_direct(e: &mut Evaluator, n: &Integer, span: Span) -> Result<Integer, ExecutionError> {
    e.check(span)?;
    e.check_stack(span)?;
    let less = match n {
        Integer::Small(n) => *n < 2,
        n => n.is_negative(),
    };
    Ok(if less {
        n.clone()
    } else {
        let a = fib_direct(e, &(n - &Integer::Small(1)), span)?;
        let b = fib_direct(e, &(n - &Integer::Small(2)), span)?;
        &a + &b
    })
}

fn visitsum(e: &mut Evaluator, f: &Function, args: &[TypedValue]) -> CompiledResult {
    fn walk(e: &mut Evaluator, v: &Value, s: &mut Integer, span: Span) -> Result<(), ExecutionError> {
        e.check(span)?;
        e.check_stack(span)?;
        match v {
            Value::Data { constructor, fields, .. } => {
                for x in fields {
                    walk(e, x, s, span)?;
                }
                if constructor == "leaf" && fields.len() == 1 {
                    if let Value::Integer(v) = &fields[0] {
                        *s = &*s + v;
                    }
                }
            }
            Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => {
                for x in xs {
                    walk(e, x, s, span)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut s = Integer::Small(0);
    walk(e, &args[0].value, &mut s, f.body.span())?;
    Ok(Some(TypedValue { value: Value::Integer(s), ty: Type::Int }))
}

impl Evaluator<'_> {
    fn captured(&self, name: &LazyLock<Ident>) -> &Value {
        &self.lookup(**name).expect("The compiler checked this name.").value
    }
    fn call_name(
        &mut self,
        name: &LazyLock<Ident>,
        args: Vec<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let callee = self.resolve_name(**name, span)?;
        self.call(callee, args, span)
    }
    fn map_get(&self, map: &Value, key: &Value, span: Span) -> Result<Option<Value>, ExecutionError> {
        let Value::Map(entries) = map else { unreachable!() };
        let at = entries.find(key).map_err(|m| self.semantic(m, span))?;
        Ok(at.map(|i| entries[i].1.clone()))
    }
    fn holds(&self, items: &Value, key: &Value, span: Span) -> Result<bool, ExecutionError> {
        match items {
            Value::Set(items) => items.holds(key),
            Value::Map(items) => items.holds(key),
            _ => unreachable!(),
        }
        .map_err(|m| self.semantic(m, span))
    }
    fn contained(&self, inner: &Value, outer: &Value, m: &Value, span: Span) -> Result<bool, ExecutionError> {
        let a = self.map_get(m, inner, span)?;
        let b = self.map_get(m, outer, span)?;
        let (Value::Location(a), Value::Location(b)) =
            (a.as_ref().unwrap_or(inner), b.as_ref().unwrap_or(outer))
        else {
            unreachable!()
        };
        match LocationNative::Contained.execute(a, Some(b)) {
            Ok(Value::Boolean(b)) => Ok(b),
            _ => unreachable!(),
        }
    }
}
fn items(v: &Value) -> &[Value] {
    match v {
        Value::Set(xs) | Value::List(xs) | Value::Tuple(xs) => xs,
        _ => unreachable!(),
    }
}
fn boolean(v: &Value) -> bool {
    matches!(v, Value::Boolean(true))
}

fn is_already_defined(e: &mut Evaluator, f: &Function, args: &[TypedValue]) -> CompiledResult {
    let span = f.body.span();
    if !args[0].value.matches(&Type::Str) || !args[1].value.matches(&f.parameter_types[1]) {
        return Ok(None);
    }
    let id = &args[0].value;
    let at = e.call_name(&GET_LOC, vec![args[1].clone()], span)?.value;
    let mut lubdefs = crate::entries::Elements::default();
    for source in [&PER_LUB, &LUB_PER_LUB] {
        let scope = e.captured(&CURRENT).clone();
        let defs = e
            .map_get(e.captured(source), &scope, span)?
            .ok_or_else(|| e.runtime_error(span, "NoSuchKey", "", vec![scope]))?;
        for def in items(&defs) {
            e.check(span)?;
            if items(def)[1].equal(id).map_err(|m| e.semantic(m, span))?
                && !lubdefs.holds(def).map_err(|m| e.semantic(m, span))?
            {
                lubdefs.push_new(def.clone());
            }
        }
    }
    let yes = Ok(Some(TypedValue { value: Value::Boolean(true), ty: Type::Bool }));
    for def in &lubdefs {
        e.check(span)?;
        if e.contained(&at, &items(def)[0], e.captured(&PHYSICAL), span)? {
            return yes;
        }
    }
    let defines = e.captured(&DEFINES).clone();
    for def in items(&defines) {
        e.check(span)?;
        let fields = items(def);
        if !fields[1].equal(id).map_err(|m| e.semantic(m, span))?
            || !e.holds(e.captured(&SCOPES), &fields[0], span)?
        {
            continue;
        }
        let config = e.resolve_name(*CONFIG, span)?;
        let test = e.field_result(&config, "isInferrable", span)?;
        let role = TypedValue { value: fields[3].clone(), ty: Type::Named("IdRole".into()) };
        if !boolean(&e.call(test, vec![role], span)?.value) {
            continue;
        }
        if e.contained(&at, &fields[0], e.captured(&PHYSICAL), span)? {
            return yes;
        }
        let outer = e.map_get(e.captured(&SCOPES), &fields[0], span)?.unwrap();
        if matches!(&outer, Value::Location(l) if l.display() == "|global-scope:///|") {
            return yes;
        }
    }
    Ok(Some(TypedValue { value: Value::Boolean(false), ty: Type::Bool }))
}

fn fire_trigger(e: &mut Evaluator, f: &Function, args: &[TypedValue]) -> CompiledResult {
    let span = f.body.span();
    let trigger = &args[0].value;
    if !trigger.matches(&Type::Loc) {
        return Ok(None);
    }
    let void = Ok(Some(TypedValue::plain(Value::Void)));
    if e.holds(e.captured(&ACTIVE), trigger, span)? {
        return void;
    }
    if let Value::Set(active) = &mut e.lookup_mut(*ACTIVE).unwrap().value {
        active.push_new(trigger.clone());
    }
    for (triggers, live, next, ty) in [
        (&TRIG_CALC, &CALCULATORS, &EVAL_CALC, "Calculator"),
        (&TRIG_REQ, &REQUIREMENTS, &EVAL_REQ, "Requirement"),
    ] {
        if let Some(jobs) = e.map_get(e.captured(triggers), trigger, span)? {
            for job in items(&jobs) {
                e.check(span)?;
                if e.holds(e.captured(live), job, span)? {
                    let job = TypedValue { value: job.clone(), ty: Type::Named(ty.into()) };
                    e.call_name(next, vec![job], span)?;
                }
            }
        }
    }
    let Some(uses) = e.map_get(e.captured(&DEF2USES), trigger, span)? else {
        return void;
    };
    for u in items(&uses) {
        e.check(span)?;
        let u = TypedValue { value: u.clone(), ty: Type::Named("Use".into()) };
        let occ = e.field_result(&u, "occ", span)?;
        let found = e
            .map_get(e.captured(&DEFINED_BY), &occ.value, span)?
            .ok_or_else(|| e.runtime_error(span, "NoSuchKey", "", vec![occ.value.clone()]))?;
        let found = items(&found);
        let mut all = true;
        for def in found {
            all &= e.holds(e.captured(&FACTS), def, span)?;
        }
        if !all {
            continue;
        }
        let open = e.lookup(*OPEN_USES).unwrap();
        let open = TypedValue { value: open.value.clone(), ty: open.ty.clone() };
        let rest = e.binary_typed("-", open, u, span)?.value;
        e.lookup_mut(*OPEN_USES).unwrap().value = rest;
        let atype = Type::Named("AType".into());
        let fact = if let [def] = found {
            TypedValue { value: e.map_get(e.captured(&FACTS), def, span)?.unwrap(), ty: atype }
        } else {
            let mut rows = crate::entries::Elements::default();
            for def in found {
                let define = e.map_get(e.captured(&DEFINITIONS), def, span)?.unwrap();
                let fact = e.map_get(e.captured(&FACTS), def, span)?.unwrap();
                let fact = TypedValue { value: fact, ty: atype.clone() };
                let fact = e.call_name(&INSTANTIATE, vec![fact], span)?.value;
                let row = Value::Tuple(vec![def.clone(), items(&define)[3].clone(), fact].into());
                if !rows.holds(&row).map_err(|m| e.semantic(m, span))? {
                    rows.push_new(row);
                }
            }
            let row = Type::Tuple(vec![Type::Loc, Type::Named("IdRole".into()), atype]);
            let rows = TypedValue { value: Value::Set(rows.into()), ty: Type::Set(row.into()) };
            e.call_name(&OVERLOADED, vec![rows], span)?
        };
        e.call_name(&ADD_FACT, vec![occ, fact], span)?;
    }
    void
}
