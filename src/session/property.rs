//! Property tests: run a test function with random arguments.
//!
//! Reference: `TestEvaluator.runTests` and `QuickCheck.test` in the pinned Rascal
//! source, and `Type.randomValue`, `RandomUtil`, and `TypeFactory.randomType` in
//! vallang 1.1.2. The generator follows the same choices and probabilities. It does
//! not give the same values, because the random number generators are different.
//! This runtime does not shrink a failing case (D48).

use std::collections::BTreeMap;

use num_bigint::BigInt;

use super::*;
use crate::standard_library::require;

const DEFAULT_TRIES: i64 = 500;
const DEFAULT_MAX_DEPTH: i64 = 5;
const DEFAULT_MAX_WIDTH: i64 = 5;
/// `DateTimeType.randomValue` uses the current time as the upper bound.
/// The runtime has no clock on every target, so it uses a fixed time (2026-12-01 UTC).
const NOW_EPOCH_SECONDS: i64 = 1_796_083_200;
const DAY_SECONDS: i64 = 86_400;

/// SplitMix64. The methods mirror the `java.util.Random` calls of the reference.
pub(super) struct Random(u64);

impl Random {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// `nextInt(bound)`: a value in `0..bound`. The bound must be positive.
    fn below(&mut self, bound: i64) -> i64 {
        debug_assert!(bound > 0);
        (self.next_u64() % bound as u64) as i64
    }
    /// `nextInt()`: any 32-bit value.
    fn int(&mut self) -> i32 {
        self.next_u64() as i32
    }
    /// `nextLong()`: any 64-bit value.
    fn long(&mut self) -> i64 {
        self.next_u64() as i64
    }
    fn boolean(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
    /// `nextDouble()`: a value in `[0, 1)`.
    fn double(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// `RandomUtil.oneEvery`.
    fn one_every(&mut self, n: i64) -> bool {
        self.below(n) == 0
    }
}

/// The character groups of `RandomUtil`.
#[derive(Clone, Copy)]
enum Chars {
    Alpha,
    Numeric,
    GeneralStrange,
    NormalUnicode,
    StrangeUnicode,
    WhiteSpace,
    StrangeWhiteSpace,
    RascalEscapes,
}

impl Chars {
    fn generate(self, random: &mut Random, length: i64, result: &mut String) {
        let ranges: &[(u32, u32)] = match self {
            Self::Alpha => &[(0x61, 0x7a), (0x41, 0x5a)],
            Self::Numeric => &[(0x30, 0x39)],
            Self::GeneralStrange => &[(0x00, 0x09), (0x21, 0x2f), (0xa1, 0xac)],
            Self::NormalUnicode => &[(0x0100, 0x0200), (0x3400, 0x4d00), (0xd000, 0xd700)],
            Self::StrangeUnicode => &[(0x12000, 0x1247f), (0x20000, 0x215ff)],
            Self::WhiteSpace => {
                let set = [' ', '\t', '\n', '\t'];
                (0..length).for_each(|_| result.push(set[random.below(4) as usize]));
                return;
            }
            Self::StrangeWhiteSpace => {
                let set = [0x85, 0xa0, 0x1680, 0x2000, 0x2028, 0x2029, 0x205f, 0x3000];
                (0..length).for_each(|_| result.push(code_point(set[random.below(8) as usize])));
                return;
            }
            Self::RascalEscapes => {
                let set = ['"', '\'', '>', '\\', '<', '@', '`'];
                (0..length).for_each(|_| result.push(set[random.below(7) as usize]));
                return;
            }
        };
        for _ in 0..length {
            let (start, stop) = ranges[random.below(ranges.len() as i64) as usize];
            let point = loop {
                let point = start + random.below((stop - start + 1) as i64) as u32;
                if assigned(point) {
                    break point;
                }
            };
            result.push(code_point(point));
        }
    }
}

fn code_point(point: u32) -> char {
    char::from_u32(point).expect("The generator ranges contain no surrogates.")
}

/// `RandomUtil.validCodePoint` for the generator ranges: the Cuneiform blocks have
/// unassigned code points.
fn assigned(point: u32) -> bool {
    !matches!(point, 0x1239a..=0x123ff | 0x1246f | 0x12475..=0x1247f)
}

/// One `MixGenerators` or `CharRanges` entry of `RandomUtil.generators`.
fn mix(random: &mut Random, generators: &[Chars], length: i64, result: &mut String) {
    let mut left = length;
    while left > 0 {
        let chunk = 1 + random.below(left);
        generators[random.below(generators.len() as i64) as usize].generate(random, chunk, result);
        left -= chunk;
    }
}

/// `RandomUtil.string`.
fn random_string(random: &mut Random, length: i64) -> String {
    use Chars::*;
    const GENERATORS: [&[Chars]; 11] = [
        &[Alpha],
        &[Alpha, Numeric],
        &[Alpha, Numeric],
        &[Numeric],
        &[NormalUnicode],
        &[Alpha, Numeric, GeneralStrange],
        &[Alpha, Numeric, WhiteSpace],
        &[StrangeWhiteSpace, WhiteSpace],
        &[NormalUnicode, StrangeUnicode],
        &[Alpha, Numeric, RascalEscapes],
        &[
            Alpha,
            Numeric,
            GeneralStrange,
            NormalUnicode,
            WhiteSpace,
            RascalEscapes,
        ],
    ];
    let generators = GENERATORS[random.below(GENERATORS.len() as i64) as usize];
    let mut result = String::new();
    if generators.len() == 1 {
        // A single CharRanges generator does not split the length into chunks.
        generators[0].generate(random, length, &mut result);
    } else {
        mix(random, generators, length, &mut result);
    }
    result
}

fn alpha(random: &mut Random, length: i64) -> String {
    let mut result = String::new();
    Chars::Alpha.generate(random, length, &mut result);
    result
}

fn alphanumeric(random: &mut Random, length: i64) -> String {
    let mut result = String::new();
    mix(random, &[Chars::Alpha, Chars::Numeric], length, &mut result);
    result
}

/// The type choices of `TypeFactory.TypeValues`, with the Rascal additions
/// `NonTerminalType` and `ReifiedType`. Each entry gives its `randomInstance` result.
#[derive(Clone, Copy, PartialEq)]
enum TypeChoice {
    Value,
    /// Abstract data types, constructors, and type parameters: the test evaluator
    /// disables random data types and type parameters, so these ask for the next type.
    Next,
    /// Aliases are disabled. `AliasType` starts a new random type.
    Fresh,
    Bool,
    DateTime,
    Int,
    List,
    Map,
    Node,
    Number,
    Rat,
    Real,
    Set,
    Loc,
    Str,
    Tuple,
    Void,
    /// `FunctionType` gives `int`.
    FunctionInt,
    /// `NonTerminalType` gives `str`.
    NonTerminalStr,
    /// `ReifiedType` gives `bool`.
    ReifiedBool,
}

const TYPE_CHOICES: [(TypeChoice, bool); 22] = {
    use TypeChoice::*;
    [
        (Value, false),
        (Next, true), // AbstractDataType
        (Fresh, false),
        (Bool, false),
        (Next, true), // ConstructorType
        (DateTime, false),
        (Int, false),
        (List, false),
        (Map, false),
        (Node, false),
        (Number, false),
        (Next, false), // ParameterType
        (Rat, false),
        (Real, false),
        (Set, false),
        (Loc, false),
        (Str, false),
        (Tuple, true),
        (FunctionInt, true),
        (Void, false),
        (NonTerminalStr, true),
        (ReifiedBool, false),
    ]
};

/// `TypeFactory.randomType` with the test configuration: no data types, aliases,
/// type parameters, or field labels.
struct TypeGenerator {
    depth: i64,
    remaining: i64,
}

impl TypeGenerator {
    fn generate(random: &mut Random, depth: i64) -> Type {
        let mut generator = Self {
            depth,
            remaining: depth,
        };
        if depth > 0 {
            generator.any(random)
        } else {
            generator.leaf(random)
        }
    }
    /// The `next` function: a random type while tries remain, then a leaf type.
    fn next(&mut self, random: &mut Random) -> Type {
        self.remaining -= 1;
        if self.remaining >= 0 {
            self.any(random)
        } else {
            self.leaf(random)
        }
    }
    /// `getRandomType`.
    fn any(&mut self, random: &mut Random) -> Type {
        let count = TYPE_CHOICES.len() as i64;
        let mut selected = TYPE_CHOICES[0.max(random.below(count) - 1) as usize];
        // The reference increases the chance of recursive types.
        while random.boolean() && !selected.1 {
            selected = TYPE_CHOICES[random.below(count) as usize];
        }
        self.instance(random, selected.0)
    }
    /// `getRandomNonRecursiveType`. The reference takes one fixed entry in the order
    /// of a hash map. This runtime takes a random leaf type.
    fn leaf(&mut self, random: &mut Random) -> Type {
        use TypeChoice::*;
        const LEAVES: [TypeChoice; 9] = [Bool, DateTime, Int, Node, Number, Rat, Real, Loc, Str];
        let leaf = LEAVES[random.below(LEAVES.len() as i64) as usize];
        self.instance(random, leaf)
    }
    fn instance(&mut self, random: &mut Random, choice: TypeChoice) -> Type {
        use TypeChoice::*;
        match choice {
            Value => Type::Value,
            Next => self.next(random),
            Fresh => Self::generate(random, self.depth),
            Bool | ReifiedBool => Type::Bool,
            DateTime => Type::DateTime,
            Int | FunctionInt => Type::Int,
            List => Type::List(Shared::from(self.next(random))),
            Map => {
                let key = self.next(random);
                Type::Map(Shared::from(key), Shared::from(self.next(random)))
            }
            Node => Type::Node,
            Number => Type::Num,
            Rat => Type::Rat,
            Real => Type::Real,
            Set => Type::Set(Shared::from(self.next(random))),
            Loc => Type::Loc,
            Str | NonTerminalStr => Type::Str,
            Tuple => {
                let arity = random.below(self.depth + 1);
                let mut fields = Vec::new();
                for _ in 0..arity {
                    // A tuple field cannot be void.
                    let field = loop {
                        let field = self.next(random);
                        if field != Type::Void {
                            break field;
                        }
                    };
                    fields.push(field);
                }
                Type::Tuple(fields.into())
            }
            Void => Type::Void,
        }
    }
}

/// The result of one test call. Reference: `QuickCheck.test`.
enum Trial {
    Passed,
    ReturnedFalse,
    Threw(ExecutionError),
}

impl Evaluator<'_> {
    /// Run a property test as `TestEvaluator.runTests` does, with a fixed seed.
    pub(super) fn property_test(
        &mut self,
        test: &Expr,
        seed: u64,
    ) -> Result<TypedValue, ExecutionError> {
        let span = test.span;
        require!(self, "runtime", "tests", span);
        let parent = self.scope;
        self.scope = self.session.scopes.allocate(parent);
        let result = self.property_test_in_scope(test, seed, span);
        self.scope = parent;
        result
    }

    fn property_test_in_scope(
        &mut self,
        test: &Expr,
        seed: u64,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let callee = self.expr(test)?;
        let function = match &callee.value {
            Value::Function(alternatives) if alternatives.len() == 1 => Some(&alternatives[0]),
            Value::Function(alternatives) => {
                let mut tests = alternatives
                    .iter()
                    .filter(|function| function.property.is_test);
                tests.next().filter(|_| tests.next().is_none())
            }
            _ => None,
        }
        .cloned()
        .ok_or_else(|| {
            self.error(
                span,
                "UnsupportedOperation",
                "A property test requires exactly one test function.",
            )
        })?;
        let callee = TypedValue::plain(Value::Function(vec![function.clone()].into()));
        if function.parameters.iter().any(|p| p.varargs) {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "Property tests with variable arguments are not supported.",
            ));
        }
        let tag = |text: &Option<String>, default: i64| -> Result<i64, ExecutionError> {
            match text {
                None => Ok(default),
                // `TestEvaluator.readIntTag` requires a positive integer.
                Some(text) => match text.parse::<i32>() {
                    Ok(value) if value >= 1 => Ok(value.into()),
                    Ok(_) => Err(self.error(
                        span,
                        "IllegalArgumentException",
                        "A test tag value is smaller than 1.",
                    )),
                    Err(_) => Err(self.error(
                        span,
                        "NumberFormatException",
                        format!("The test tag value {text:?} is not an integer."),
                    )),
                },
            }
        };
        let property = &function.property;
        let max_depth = tag(&property.max_depth, DEFAULT_MAX_DEPTH)?;
        let max_width = tag(&property.max_width, DEFAULT_MAX_WIDTH)?;
        let formals = function.parameter_types.clone();
        // A test without parameters needs no random arguments.
        let tries = if formals.is_empty() {
            1
        } else {
            tag(&property.tries, DEFAULT_TRIES)?
        };
        let expected = property.expected.clone();
        let mut random = Random::new(seed);
        for attempt in 0..tries {
            let mut bindings = crate::VecMap::new();
            let mut args = Vec::new();
            for formal in &formals {
                args.push(self.random_value(
                    &mut random,
                    formal,
                    &mut bindings,
                    max_depth,
                    max_width,
                    span,
                )?);
            }
            let shown = args
                .iter()
                .map(Value::display)
                .collect::<Vec<_>>()
                .join(", ");
            let trial = match self.call(
                callee.clone(),
                args.into_iter().map(TypedValue::plain).collect(),
                span,
            ) {
                Ok(TypedValue {
                    value: Value::Boolean(true),
                    ..
                }) => Trial::Passed,
                Ok(_) => Trial::ReturnedFalse,
                // Interruption and resource limits stop the test run.
                Err(error) if matches!(error.kind(), Some("Interrupted" | "ResourceLimit")) => {
                    return Err(error)
                }
                Err(error) => Trial::Threw(error),
            };
            let report = |e: &mut Self, reason: &str| {
                e.output.push_str(&format!(
                    "Test failed at try {} with seed {seed}: {reason}\nArguments: {shown}\n",
                    attempt + 1
                ));
            };
            match (trial, &expected) {
                (Trial::Passed, None) => {}
                (Trial::Threw(error), Some(name)) if expected_exception(&error, name) => {}
                (Trial::Threw(error), _) => {
                    report(self, "the test threw an exception.");
                    return Err(error);
                }
                (Trial::Passed | Trial::ReturnedFalse, Some(name)) => {
                    report(
                        self,
                        &format!("the test did not throw the expected exception {name}."),
                    );
                    return Ok(TypedValue::plain(Value::Boolean(false)));
                }
                (Trial::ReturnedFalse, None) => {
                    report(self, "the test returned false.");
                    return Ok(TypedValue::plain(Value::Boolean(false)));
                }
            }
        }
        Ok(TypedValue::plain(Value::Boolean(true)))
    }

    /// `Type.randomValue`.
    fn random_value(
        &mut self,
        random: &mut Random,
        ty: &Type,
        bindings: &mut crate::VecMap<Type>,
        depth: i64,
        width: i64,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        self.check(span)?;
        Ok(match ty {
            Type::Label(ty, _) => {
                return self.random_value(random, ty, bindings, depth, width, span)
            }
            Type::Bool => Value::Boolean(random.boolean()),
            Type::Int => Value::Integer(random_integer(random, depth).into()),
            Type::Real => Value::Real(Box::new(random_real(random, depth))),
            Type::Rat => Value::Rational(Box::new(random_rational(random))),
            Type::Num => {
                let ty = [Type::Int, Type::Real, Type::Rat][random.below(3) as usize].clone();
                return self.random_value(random, &ty, bindings, depth, width, span);
            }
            Type::Str => {
                if random.boolean() || depth <= 0 {
                    Value::String(String::new())
                } else {
                    let length = 1 + random.below(depth + 3);
                    Value::String(random_string(random, length))
                }
            }
            Type::Loc => Value::Location(random_location(random, depth).into()),
            Type::DateTime => {
                let low = -700 * DAY_SECONDS;
                let high = NOW_EPOCH_SECONDS + 700 * DAY_SECONDS;
                let seconds = low + random.below(high - low);
                let value =
                    crate::datetime::DateTimeValue::from_epoch_millis(seconds as i128 * 1000)
                        .expect("The generated time is in the supported range.");
                Value::DateTime(Box::new(value))
            }
            Type::Void => {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "void can not be instantiated",
                ))
            }
            Type::Value => {
                // `ValueType.randomValue` generates a random non-void type first.
                let ty = loop {
                    let ty = TypeGenerator::generate(random, depth);
                    if ty != Type::Void {
                        break ty;
                    }
                };
                return self.random_value(random, &ty, bindings, depth, width, span);
            }
            Type::Node => {
                let name = if random.boolean() {
                    let length = 1 + random.below(5);
                    random_string(random, length)
                } else {
                    let length = random.below(5);
                    alpha(random, length)
                };
                let arity = if depth <= 0 { 0 } else { random.below(depth) };
                let mut children = Vec::new();
                for _ in 0..arity {
                    children.push(self.random_value(
                        random,
                        &Type::Value,
                        bindings,
                        depth - 1,
                        width,
                        span,
                    )?);
                }
                let mut keywords = BTreeMap::new();
                if random.one_every(4) && depth > 0 {
                    let count = 1 + random.below(depth);
                    for _ in 0..count {
                        let mut name = String::new();
                        while name.is_empty() {
                            name = alpha(random, 3);
                        }
                        name += &alphanumeric(random, 4);
                        let value = self.random_value(
                            random,
                            &Type::Value,
                            bindings,
                            depth - 1,
                            width,
                            span,
                        )?;
                        keywords.insert(name, value);
                    }
                }
                Value::Node {
                    name,
                    children: children.into(),
                    keywords: keywords.into(),
                }
            }
            Type::List(element) => {
                let mut values = Vec::new();
                if depth > 0 && random.boolean() {
                    let size = width.min(1 + random.below(depth));
                    if **element != Type::Void {
                        for _ in 0..size {
                            values.push(self.random_value(
                                random,
                                element,
                                bindings,
                                depth - 1,
                                width,
                                span,
                            )?);
                        }
                    }
                }
                Value::List(values.into())
            }
            Type::Set(element) => {
                let mut values = crate::entries::Elements::default();
                if depth > 0 && random.boolean() {
                    let size = width.min(1 + random.below(depth));
                    if **element != Type::Void {
                        for _ in 0..size {
                            // The reference keeps the depth for set elements.
                            let value =
                                self.random_value(random, element, bindings, depth, width, span)?;
                            if !values.holds(&value).map_err(|m| self.semantic(m, span))? {
                                values.push_new(value);
                            }
                        }
                    }
                }
                Value::Set(values.into())
            }
            Type::Map(key_type, value_type) => {
                let mut entries = crate::entries::Entries::default();
                if depth > 0 && random.boolean() {
                    let size = width.min(1 + random.below(depth));
                    if **key_type != Type::Void && **value_type != Type::Void {
                        for _ in 0..size {
                            let key = self.random_value(
                                random,
                                key_type,
                                bindings,
                                depth - 1,
                                width,
                                span,
                            )?;
                            let value = self.random_value(
                                random,
                                value_type,
                                bindings,
                                depth - 1,
                                width,
                                span,
                            )?;
                            // IMapWriter.put replaces the value of an existing key.
                            match entries.find(&key).map_err(|m| self.semantic(m, span))? {
                                Some(index) => *entries.value_mut(index) = value,
                                None => entries.push_new((key, value)),
                            }
                        }
                    }
                }
                Value::Map(entries.into())
            }
            Type::Tuple(fields) => {
                let mut values = Vec::new();
                for field in fields {
                    values.push(self.random_value(
                        random,
                        field,
                        bindings,
                        depth - 1,
                        width,
                        span,
                    )?);
                }
                Value::Tuple(values.into())
            }
            Type::Parameter(name, bound) => {
                // `ParameterType.randomValue` uses the bound and then binds the parameter.
                let value = self.random_value(random, bound, bindings, depth, width, span)?;
                let actual = value.ty();
                let bound = match bindings.get(name) {
                    Some(old) => old.lub(&actual),
                    None => actual,
                };
                bindings.insert(name.clone(), bound);
                value
            }
            Type::Applied(name, args) if name == "type" && args.len() == 1 => {
                // `ReifiedType.randomValue` reifies the type argument.
                self.reify_with_grammar(&args[0])
                    .map_err(|m| self.semantic(m, span))?
            }
            Type::Named(name) | Type::Applied(name, _)
                if self.session.datatypes.contains_key(name.as_str()) =>
            {
                return self.random_data(random, ty, bindings, depth, width, span);
            }
            _ => {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    format!("Random values of type {} are not supported.", ty.name()),
                ))
            }
        })
    }

    /// `RandomUtil.randomADT` and `generateConstructor`.
    fn random_data(
        &mut self,
        random: &mut Random,
        ty: &Type,
        bindings: &mut crate::VecMap<Type>,
        depth: i64,
        width: i64,
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let (name, arguments) = match ty {
            Type::Named(name) => (*name, Vec::new()),
            Type::Applied(name, arguments) => (*name, arguments.to_vec()),
            _ => unreachable!("The caller selects data types."),
        };
        let datatype = self.session.datatypes[name.as_str()].clone();
        // `uninstantiatedADT.match(type, bindings)` binds the data type parameters.
        let mut data_bindings = crate::VecMap::new();
        for (parameter, argument) in datatype.parameters.iter().zip(&arguments) {
            if let Type::Parameter(parameter, _) = parameter {
                data_bindings.insert(parameter.clone(), argument.clone());
            }
        }
        let mut candidates = Vec::new();
        for (constructor, fields) in &datatype.constructors {
            candidates.push((constructor.clone(), fields.clone()));
            for overload in datatype.overloads.get(constructor).into_iter().flatten() {
                candidates.push((constructor.clone(), overload.clone()));
            }
        }
        if candidates.is_empty() {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                format!("can not generate constructors for non-existing ADT: {name}"),
            ));
        }
        let mut resolved = Vec::new();
        for (constructor, fields) in candidates {
            let mut types = Vec::new();
            for (field, _) in &fields.positional {
                let field = crate::generics::substitute(field, &data_bindings);
                types.push(self.resolve_type(&field, span)?);
            }
            let mut keywords = Vec::new();
            for keyword in &fields.keywords {
                let field = crate::generics::substitute(&keyword.ty, &data_bindings);
                keywords.push((keyword.name, self.resolve_type(&field, span)?));
            }
            resolved.push((constructor, types, keywords));
        }
        let mut selected = random.below(resolved.len() as i64) as usize;
        if depth <= 0 {
            // Find a constructor that does not add depth, in declaration order.
            let original = selected;
            let mut next = 0;
            while increases_depth(&resolved[selected].1, &self.session.datatypes)
                && next < resolved.len()
            {
                selected = next;
                next += 1;
            }
            if increases_depth(&resolved[selected].1, &self.session.datatypes) {
                selected = original;
            }
        }
        let (constructor, types, keyword_types) = resolved.swap_remove(selected);
        let mut args = Vec::new();
        for field in &types {
            args.push(TypedValue::plain(self.random_value(
                random,
                field,
                bindings,
                depth - 1,
                width,
                span,
            )?));
        }
        let mut keywords = crate::VecMap::new();
        if !keyword_types.is_empty() && random.below(3) == 0 && depth > 0 {
            for (keyword, ty) in &keyword_types {
                if random.boolean() {
                    continue;
                }
                let value = self.random_value(random, ty, bindings, depth - 1, width, span)?;
                keywords.insert(keyword.to_string(), TypedValue::plain(value));
            }
        }
        let Some(callee) = self.qualified_constructor(&name, &constructor, span)? else {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                format!(
                    "The constructor {name}::{constructor} is not visible to the property test."
                ),
            ));
        };
        Ok(self
            .call_with_keywords(callee, args, keywords, None, span)?
            .value)
    }
}

/// `QuickCheck.wasExpectedException`: a thrown string with the expected text, a thrown
/// constructor with the expected name, or a runtime error of the expected kind.
fn expected_exception(error: &ExecutionError, expected: &str) -> bool {
    match error {
        ExecutionError::Thrown(thrown) => match &thrown.value {
            Value::String(text) => text == expected,
            Value::Data { constructor, .. } => constructor == expected,
            _ => false,
        },
        ExecutionError::Diagnostic(diagnostic) => diagnostic.kind == expected,
        ExecutionError::Transfer(_) => false,
    }
}

/// `RandomUtil.alwaysIncreasesDepth`.
fn increases_depth(fields: &[Type], datatypes: &crate::fields::Datatypes) -> bool {
    fields.iter().any(|field| match field.unlabel() {
        Type::Named(name) | Type::Applied(name, _) => datatypes.contains_key(name.as_str()),
        Type::Tuple(fields) => increases_depth(fields, datatypes),
        _ => false,
    })
}

/// `IntegerType.randomValue`.
fn random_integer(random: &mut Random, depth: i64) -> BigInt {
    if random.one_every(5) && depth > 1 {
        return BigInt::from(random.int());
    }
    if random.one_every(5) {
        return BigInt::from(random.below(10));
    }
    if random.one_every(5) {
        return BigInt::from(-random.below(10));
    }
    if random.one_every(20) && depth > 1 {
        // Sometimes a very large number.
        let mut result = BigInt::from(random.long());
        loop {
            result *= BigInt::from(random.long());
            // `nextFloat() > 0.4`.
            if random.double() <= 0.4 {
                break;
            }
        }
        return result + BigInt::from(random.int());
    }
    BigInt::from(0)
}

/// `vf.real(double)`: the decimal spelling of the double.
fn real_from(value: f64) -> crate::decimal::Decimal {
    crate::decimal::Decimal::parse(&format!("{value:?}"))
        .expect("A finite double has a decimal spelling.")
}

/// `RealType.randomValue`.
fn random_real(random: &mut Random, depth: i64) -> crate::decimal::Decimal {
    if random.one_every(5) {
        return real_from(10.0 * random.double());
    }
    if random.one_every(5) {
        return real_from(-10.0 * random.double());
    }
    if random.one_every(10) {
        return real_from(random.double());
    }
    if random.one_every(10) {
        return real_from(-random.double());
    }
    if random.one_every(20) && depth > 0 {
        let base = real_from(random.double());
        let factor = crate::decimal::Decimal::integer(&BigInt::from(random.below(10_000)))
            .expect("A small integer is a decimal.");
        let offset = crate::decimal::Decimal::integer(&(BigInt::from(random.int()) + 1000))
            .expect("A small integer is a decimal.");
        return base
            .multiply(&factor)
            .and_then(|r| r.multiply(&offset))
            .expect("The product of small decimals is in range.");
    }
    real_from(0.0)
}

/// `RationalType.randomValue`: `vf.rational(nextInt(), nextInt() + 1)` with Java
/// integer overflow.
fn random_rational(random: &mut Random) -> crate::rational::Rational {
    loop {
        let numerator = random.int();
        let denominator = random.int().wrapping_add(1);
        if let Ok(value) =
            crate::rational::Rational::new(BigInt::from(numerator), BigInt::from(denominator))
        {
            return value;
        }
    }
}

/// `SourceLocationType.randomValue`.
fn random_location(random: &mut Random, depth: i64) -> crate::location::SourceLocationValue {
    use crate::location::SourceLocationValue;
    let length = 1 + random.below(depth.max(1));
    let scheme = alpha(random, length);
    let mut path = String::new();
    while !random.one_every(3) && depth > 0 {
        path.push('/');
        let length = 1 + random.below(5);
        if random.double() < 0.9 {
            path += &alphanumeric(random, length);
        } else {
            path += &random_string(random, length);
        }
    }
    if path.is_empty() {
        path.push('/');
    }
    let mut authority = String::new();
    if random.one_every(4) {
        let length = 1 + random.below(6);
        authority = alphanumeric(random, length);
    }
    let mut query = String::new();
    if random.one_every(30) && depth > 0 {
        while !random.one_every(3) {
            if !query.is_empty() {
                query.push('&');
            }
            let length = 1 + random.below(4);
            query += &alpha(random, length);
            query.push('=');
            let length = 1 + random.below(4);
            query += &alphanumeric(random, length);
        }
    }
    let mut fragment = String::new();
    if random.one_every(5) && depth > 0 {
        let length = 1 + random.below(5);
        fragment = alphanumeric(random, length);
    }
    fn optional(text: &str) -> Option<&str> {
        (!text.is_empty()).then_some(text)
    }
    let Ok(location) = SourceLocationValue::from_binary_parts(
        &scheme,
        &authority,
        &path,
        optional(&query),
        optional(&fragment),
    ) else {
        // The reference uses this location after a URI syntax error.
        return SourceLocationValue::from_binary_parts("tmp", "", "/", None, None)
            .expect("The fallback location is valid.");
    };
    if random.one_every(10) && depth > 0 {
        let bound = if random.one_every(10) {
            i32::MAX as i64
        } else {
            512
        };
        let region = if random.one_every(3) {
            let begin_line = random.below(bound);
            let end_line = begin_line + random.below(bound);
            let offset = random.below(bound);
            let length = random.below(bound);
            let begin_column = random.below(bound);
            let end_column = random.below(bound);
            // `Math.addExact` fails when the end line is not a 32-bit value.
            i32::try_from(end_line).ok().map(|end_line| {
                (
                    offset as i32,
                    length as i32,
                    Some((
                        (begin_line as i32, begin_column as i32),
                        (end_line, end_column as i32),
                    )),
                )
            })
        } else {
            let offset = random.below(bound);
            let length = random.below(bound);
            Some((offset as i32, length as i32, None))
        };
        // The reference keeps the plain location when the region is not valid.
        if let Some((offset, length, lines)) = region {
            if let Ok(result) = location.clone().with_binary_region(offset, length, lines) {
                return result;
            }
        }
    }
    location
}
