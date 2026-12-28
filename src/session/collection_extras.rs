//! Portable collection operations from List.rsc, Set.rsc, and Prelude.java.

use super::*;
use crate::standard_library::{contains, linked, require};

const LIST: &[&str] = &[
    "sort",
    "takeWhile",
    "merge",
    "mix",
    "upTill",
    "toMap",
    "toMapUnique",
    "zip2",
    "isSorted",
    "shuffle",
    "group",
    "unzip2",
    "unzip3",
    "top",
];
const SET: &[&str] = &[
    "sort",
    "power",
    "power1",
    "toMap",
    "toMapUnique",
    "getSingleFrom",
    "group",
    "classify",
    "index",
];

pub(super) fn exports(module: &str, name: &str) -> bool {
    match module {
        "List" => LIST.contains(&name),
        "Set" => SET.contains(&name),
        _ => false,
    }
}

/// java.util.Random, for `shuffle(list, seed)`.
struct JavaRandom(u64);

impl JavaRandom {
    const MASK: u64 = (1 << 48) - 1;

    /// Prelude.shuffle: `new Random(2305843009213693951L * seed.hashCode())`.
    fn for_shuffle(seed: &num_bigint::BigInt) -> Self {
        let seed = 2305843009213693951_i64.wrapping_mul(integer_hash(seed) as i64);
        Self((seed as u64 ^ 0x5DEECE66D) & Self::MASK)
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.0 = (self.0.wrapping_mul(0x5DEECE66D).wrapping_add(0xB)) & Self::MASK;
        (self.0 >> (48 - bits)) as i32
    }

    fn next_int(&mut self, bound: i32) -> i32 {
        let mut r = self.next(31);
        let m = bound - 1;
        if (bound & m) == 0 {
            return ((bound as i64 * r as i64) >> 31) as i32;
        }
        let mut u = r;
        loop {
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(m) >= 0 {
                return r;
            }
            u = self.next(31);
        }
    }
}

/// vallang `IInteger.hashCode`: IntegerValue for 32-bit values, else BigInteger.hashCode.
fn integer_hash(value: &num_bigint::BigInt) -> i32 {
    use num_traits::ToPrimitive;
    if let Some(value) = value.to_i32() {
        return small_integer_hash(value) as i32;
    }
    let (sign, digits) = value.to_u32_digits();
    let mut h: i32 = 0;
    for digit in digits.iter().rev() {
        h = (31_i64 * h as i64 + *digit as i64) as i32;
    }
    match sign {
        num_bigint::Sign::Minus => h.wrapping_neg(),
        _ => h,
    }
}

fn small_integer_hash(value: i32) -> u32 {
    let mut hash = value as u32 ^ 0x85ebca6b;
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0x5bd1e995);
    hash ^ (hash >> 15)
}

// Capsule emits a node's payload before it visits that node's children.
// The small integer hash is one-to-one, so distinct keys never collide.
fn integer_payload_order(entries: &[(u32, Value)], shift: u32, output: &mut Vec<Value>) {
    let bucket = |entry: &(u32, Value)| (entry.0 >> shift) & 31;
    let groups = || entries.chunk_by(|a, b| bucket(a) == bucket(b));
    for group in groups() {
        if let [(_, value)] = group {
            output.push(value.clone());
        }
    }
    for group in groups() {
        if group.len() > 1 {
            if shift == 30 {
                output.extend(group.iter().map(|(_, value)| value.clone()));
            } else {
                integer_payload_order(group, shift + 5, output);
            }
        }
    }
}

fn extra_typed(value: Value, ty: Type) -> TypedValue {
    TypedValue { value, ty }
}
fn extra_list(values: Vec<Value>, element: &Type) -> TypedValue {
    extra_typed(
        Value::List(values.into()),
        Type::List(Shared::from(element.clone())),
    )
}

impl Evaluator<'_> {
    pub(super) fn integer_collection_order(
        &self,
        values: crate::shared::Shared<crate::entries::Elements>,
        span: Span,
    ) -> Result<crate::shared::Shared<crate::entries::Elements>, ExecutionError> {
        if values.len() < 2 {
            return Ok(values);
        }
        let mut entries = Vec::new();
        for value in values.iter() {
            self.check(span)?;
            let Value::Integer(key) = value else {
                return Ok(values);
            };
            let Some(key) = key.to_i32() else {
                return Ok(values);
            };
            entries.push((small_integer_hash(key), value.clone()));
        }
        entries.sort_by_key(|(hash, _)| {
            (0..=30).step_by(5).fold(0u64, |key, shift| {
                (key << 5) | u64::from((hash >> shift) & 31)
            })
        });
        let mut ordered = Vec::with_capacity(entries.len());
        integer_payload_order(&entries, 0, &mut ordered);
        Ok(ordered.into())
    }

    pub(super) fn collection_extra(
        &mut self,
        module: &str,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        if !exports(module, name) || (name == "sort" && args.len() == 1) {
            return None;
        }
        Some(self.collection_extra_result(module, name, args, span))
    }

    fn collection_extra_result(
        &mut self,
        module: &str,
        name: &str,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if const { !linked("List", LIST) && !linked("Set", SET) } || !contains(module, name) {
            return Err(self.not_linked(module, name, span));
        }
        self.check(span)?;
        if name == "upTill" {
            if args.len() != 1 {
                return Err(self.extra_signature(span));
            }
            let n = self.library_integer(&args[0], span)?;
            // Prelude.java:1913 uses intValue. Do not truncate large integers.
            if n > i32::MAX as i64 || n < i32::MIN as i64 {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "This count exceeds the supported integer range.",
                ));
            }
            if n < 0 {
                // The JVM result for a negative count depends on its private cache.
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "Negative upTill counts are not supported.",
                ));
            }
            let mut values = Vec::new();
            for i in 0..n {
                self.check(span)?;
                values.push(Value::Integer(i.into()));
            }
            return Ok(extra_list(values, &Type::Int));
        }
        let Some(first) = args.first() else {
            return Err(self.extra_signature(span));
        };
        let (xs, element) = match (&first.value, first.ty.unlabel(), module) {
            (Value::List(xs), Type::List(t), "List") | (Value::Set(xs), Type::Set(t), "Set") => {
                (xs.as_slice(), t.as_ref())
            }
            _ => return Err(self.extra_signature(span)),
        };
        match name {
            "sort" if args.len() == 2 => {
                let Type::Function(_, parameters) = args[1].ty.unlabel() else {
                    return Err(self.extra_signature(span));
                };
                self.extra_bool_callback(&args[1], &[element.clone(), element.clone()], span)?;
                // JavaMethod binds the comparator first, then the collection element type.
                let parameter = Type::Parameter("sort:element".into(), Shared::from(Type::Value));
                let mut bindings = crate::VecMap::new();
                if !parameters
                    .iter()
                    .rev()
                    .chain(std::iter::once(element))
                    .all(|actual| crate::generics::match_type(&parameter, actual, &mut bindings))
                {
                    return Err(self.extra_signature(span));
                }
                let result_element = crate::generics::substitute(&parameter, &bindings);
                let values = self.extra_sort(xs, element, &args[1], span)?;
                Ok(extra_list(values, &result_element))
            }
            "takeWhile" if args.len() == 2 => {
                self.extra_bool_callback(&args[1], std::slice::from_ref(element), span)?;
                let mut values = Vec::new();
                for x in xs {
                    self.check(span)?;
                    if !self.extra_predicate(
                        &args[1],
                        vec![extra_typed(x.clone(), element.clone())],
                        span,
                    )? {
                        break;
                    }
                    values.push(x.clone());
                }
                Ok(extra_list(values, element))
            }
            "merge" | "mix"
                if (name == "merge" && (2..=3).contains(&args.len()))
                    || (name == "mix" && args.len() == 2) =>
            {
                let (Value::List(ys), Type::List(other)) = (&args[1].value, args[1].ty.unlabel())
                else {
                    return Err(self.extra_signature(span));
                };
                let joined = element.lub(other);
                let callback = args.get(2);
                if let Some(callback) = callback {
                    self.extra_bool_callback(callback, &[joined.clone(), joined.clone()], span)?;
                }
                let mut values = Vec::new();
                let (mut i, mut j) = (0, 0);
                while i < xs.len() && j < ys.len() {
                    self.check(span)?;
                    if name == "mix" {
                        values.push(xs[i].clone());
                        values.push(ys[j].clone());
                        i += 1;
                        j += 1;
                        continue;
                    }
                    let left = extra_typed(xs[i].clone(), joined.clone());
                    let right = extra_typed(ys[j].clone(), joined.clone());
                    let take_left = if let Some(callback) = callback {
                        self.extra_predicate(callback, vec![left, right], span)?
                    } else {
                        matches!(
                            self.binary_typed("<=", left, right, span)?.value,
                            Value::Boolean(true)
                        )
                    };
                    if take_left {
                        values.push(xs[i].clone());
                        i += 1;
                    } else {
                        values.push(ys[j].clone());
                        j += 1;
                    }
                }
                for x in xs[i..].iter().chain(&ys[j..]) {
                    self.check(span)?;
                    values.push(x.clone());
                }
                Ok(extra_list(values, &joined))
            }
            "toMap" | "toMapUnique" if args.len() == 1 => {
                let (key, value) = match element.unlabel() {
                    Type::Tuple(fields) if fields.len() == 2 => {
                        (fields[0].unlabel().clone(), fields[1].unlabel().clone())
                    }
                    Type::Void => (Type::Void, Type::Void),
                    _ => return Err(self.extra_signature(span)),
                };
                let mut entries: Vec<(Value, Value)> = Vec::new();
                for x in xs {
                    self.check(span)?;
                    let Value::Tuple(fields) = x else {
                        return Err(self.extra_signature(span));
                    };
                    if fields.len() != 2 {
                        return Err(self.extra_signature(span));
                    }
                    let mut found = None;
                    for (index, (k, _)) in entries.iter().enumerate() {
                        self.check(span)?;
                        if k.equal(&fields[0]).map_err(|m| self.semantic(m, span))? {
                            found = Some(index);
                            break;
                        }
                    }
                    if let Some(index) = found {
                        if name == "toMapUnique" {
                            // Prelude.toMapUnique throws MultipleKey(key, first, second).
                            return Err(self.runtime_error(
                                span,
                                "MultipleKey",
                                "The collection contains a duplicate map key.",
                                vec![
                                    fields[0].clone(),
                                    entries[index].1.clone(),
                                    fields[1].clone(),
                                ],
                            ));
                        }
                        // Prelude.toMap(ISet) collects a set per key. The tuples of a
                        // relation are distinct, so the values of one key are distinct.
                        let (Value::List(values) | Value::Set(values)) = &mut entries[index].1
                        else {
                            unreachable!()
                        };
                        values.push(fields[1].clone());
                    } else {
                        entries.push((
                            fields[0].clone(),
                            match (name, module) {
                                ("toMap", "Set") => Value::Set(vec![fields[1].clone()].into()),
                                ("toMap", _) => Value::List(vec![fields[1].clone()].into()),
                                _ => fields[1].clone(),
                            },
                        ));
                    }
                }
                let result_value = match (name, module) {
                    ("toMap", "Set") => Type::Set(Shared::from(value)),
                    ("toMap", _) => Type::List(Shared::from(value)),
                    _ => value,
                };
                Ok(extra_typed(
                    Value::Map(entries.into()),
                    Type::Map(Shared::from(key), Shared::from(result_value)),
                ))
            }
            // List.rsc zip2(a, b) and zip2(a, defA, b, defB).
            "zip2" if args.len() == 2 || args.len() == 4 => {
                let other = &args[args.len() / 2];
                let (Value::List(ys), Type::List(other_element)) =
                    (&other.value, other.ty.unlabel())
                else {
                    return Err(self.extra_signature(span));
                };
                let (mut left, mut right) = (xs.to_vec(), ys.to_vec());
                let (mut first_type, mut second_type) =
                    (element.clone(), other_element.as_ref().clone());
                if args.len() == 4 {
                    // `&T defA` and `&U defB` pad the shorter list.
                    first_type = first_type.lub(&args[1].ty);
                    second_type = second_type.lub(&args[3].ty);
                    while left.len() < right.len() {
                        self.check(span)?;
                        left.push(args[1].value.clone());
                    }
                    while right.len() < left.len() {
                        self.check(span)?;
                        right.push(args[3].value.clone());
                    }
                } else if left.len() != right.len() {
                    return Err(self.runtime_error(
                        span,
                        "IllegalArgument",
                        "List size mismatch",
                        vec![
                            Value::Tuple(
                                vec![
                                    Value::Integer(left.len().into()),
                                    Value::Integer(right.len().into()),
                                ]
                                .into(),
                            ),
                            Value::String("List size mismatch".into()),
                        ],
                    ));
                }
                let mut values = Vec::with_capacity(left.len());
                for (a, b) in left.into_iter().zip(right) {
                    self.check(span)?;
                    values.push(Value::Tuple(vec![a, b].into()));
                }
                let pair = Type::Tuple(
                    vec![
                        Type::Label(Shared::from(first_type), "first".into()),
                        Type::Label(Shared::from(second_type), "second".into()),
                    ]
                    .into(),
                );
                Ok(extra_list(values, &pair))
            }
            "power" | "power1" if args.len() == 1 => {
                let mut subsets = vec![Value::Set(Vec::new().into())];
                for x in xs {
                    self.check(span)?;
                    let count = subsets.len();
                    for i in 0..count {
                        self.check(span)?;
                        let Value::Set(previous) = &subsets[i] else {
                            unreachable!()
                        };
                        let mut subset = Vec::new();
                        for value in previous {
                            self.check(span)?;
                            subset.push(value.clone());
                        }
                        subset.push(x.clone());
                        subsets.push(Value::Set(subset.into()));
                    }
                }
                if name == "power1" {
                    subsets.remove(0);
                }
                Ok(extra_typed(
                    Value::Set(subsets.into()),
                    Type::Set(Shared::from(Type::Set(Shared::from(element.clone())))),
                ))
            }
            "isSorted" if args.len() == 1 => self.is_sorted(xs, element, None, span),
            "shuffle" if args.len() <= 2 => {
                let mut values = xs.to_vec();
                let mut random = match args.get(1) {
                    Some(seed) => {
                        let Value::Integer(seed) = &seed.value else {
                            return Err(self.extra_signature(span));
                        };
                        Some(JavaRandom::for_shuffle(&seed.big()))
                    }
                    None => None,
                };
                // IList.shuffle: Fisher-Yates from the last index down.
                for i in (1..values.len()).rev() {
                    self.check(span)?;
                    let j = match &mut random {
                        Some(random) => random.next_int(i as i32 + 1) as usize,
                        None => crate::entropy::random_index(i + 1)
                            .map_err(|message| self.error(span, "UnsupportedOperation", message))?,
                    };
                    values.swap(i, j);
                }
                Ok(extra_list(values, element))
            }
            "group" if args.len() == 2 && module == "List" => {
                self.extra_bool_callback(&args[1], &[element.clone(), element.clone()], span)?;
                // List.rsc: `[hd, *takeWhile(tl, bool (&T a) { return similar(a, hd); })]`.
                let mut groups = Vec::new();
                let mut start = 0;
                while start < xs.len() {
                    let head = &xs[start];
                    let mut end = start + 1;
                    while end < xs.len()
                        && self.extra_predicate(
                            &args[1],
                            vec![
                                extra_typed(xs[end].clone(), element.clone()),
                                extra_typed(head.clone(), element.clone()),
                            ],
                            span,
                        )?
                    {
                        end += 1;
                    }
                    groups.push(Value::List(xs[start..end].to_vec().into()));
                    start = end;
                }
                Ok(extra_list(
                    groups,
                    &Type::List(Shared::from(element.clone())),
                ))
            }
            "group" if args.len() == 2 => {
                self.extra_bool_callback(&args[1], &[element.clone(), element.clone()], span)?;
                let similar = &args[1];
                // Set.rsc: sort with `similar(a,b) ? false : a < b`, then take runs of
                // elements similar to the head of each run.
                let sorted = self.extra_sort_by(xs, span, |e, a, b| {
                    let (a, b) = (
                        extra_typed(a.clone(), element.clone()),
                        extra_typed(b.clone(), element.clone()),
                    );
                    if e.extra_predicate(similar, vec![a.clone(), b.clone()], span)? {
                        return Ok(false);
                    }
                    Ok(matches!(
                        e.binary_typed("<", a, b, span)?.value,
                        Value::Boolean(true)
                    ))
                })?;
                let mut groups = Vec::new();
                let mut start = 0;
                while start < sorted.len() {
                    let head = &sorted[start];
                    let mut end = start + 1;
                    while end < sorted.len()
                        && self.extra_predicate(
                            similar,
                            vec![
                                extra_typed(sorted[end].clone(), element.clone()),
                                extra_typed(head.clone(), element.clone()),
                            ],
                            span,
                        )?
                    {
                        end += 1;
                    }
                    // The runs are disjoint and not empty, so the groups are distinct sets.
                    groups.push(Value::Set(sorted[start..end].to_vec().into()));
                    start = end;
                }
                Ok(extra_typed(
                    Value::Set(groups.into()),
                    Type::Set(Shared::from(Type::Set(Shared::from(element.clone())))),
                ))
            }
            // Set.rsc: `toMap({<getClass(e),e> | e <- input})`.
            "classify" if args.len() == 2 => {
                let Type::Function(result, parameters) = args[1].ty.unlabel() else {
                    return Err(self.extra_signature(span));
                };
                if parameters.len() != 1 {
                    return Err(self.extra_signature(span));
                }
                let mut entries: Vec<(Value, Vec<Value>)> = Vec::new();
                for x in xs {
                    self.check(span)?;
                    let key = self.call(
                        args[1].clone(),
                        vec![extra_typed(x.clone(), element.clone())],
                        span,
                    )?;
                    let mut found = None;
                    for (index, (k, _)) in entries.iter().enumerate() {
                        if k.equal(&key.value).map_err(|m| self.semantic(m, span))? {
                            found = Some(index);
                            break;
                        }
                    }
                    match found {
                        Some(index) => entries[index].1.push(x.clone()),
                        None => entries.push((key.value, vec![x.clone()])),
                    }
                }
                let entries: Vec<(Value, Value)> = entries
                    .into_iter()
                    .map(|(k, vs)| (k, Value::Set(vs.into())))
                    .collect();
                Ok(extra_typed(
                    Value::Map(entries.into()),
                    Type::Map(
                        Shared::from(result.unlabel().clone()),
                        Shared::from(Type::Set(Shared::from(element.clone()))),
                    ),
                ))
            }
            // List.rsc: `&T top([&T t, *&T _]) = t;`. An empty list fails the pattern.
            "top" if args.len() == 1 => match xs.first() {
                Some(x) => Ok(extra_typed(x.clone(), element.clone())),
                None => Err(self.runtime_error(
                    span,
                    "CallFailed",
                    "top requires a list with at least one element.",
                    vec![Value::List(vec![first.value.clone()].into())],
                )),
            },
            // Set.rsc: `sl = toList(s); return (sl[i] : i | i <- index(sl));`.
            "index" if args.len() == 1 => {
                let entries: Vec<(Value, Value)> = xs
                    .iter()
                    .enumerate()
                    .map(|(i, x)| (x.clone(), Value::Integer(i.into())))
                    .collect();
                Ok(extra_typed(
                    Value::Map(entries.into()),
                    Type::Map(Shared::from(element.clone()), Shared::from(Type::Int)),
                ))
            }
            // Set.rsc: `getFirstFrom(st) when size(st) == 1`.
            "getSingleFrom" if args.len() == 1 && xs.len() == 1 => {
                Ok(extra_typed(xs[0].clone(), element.clone()))
            }
            // The `when` condition fails: the JVM throws CallFailed([st]).
            "getSingleFrom" if args.len() == 1 => Err(self.runtime_error(
                span,
                "CallFailed",
                "getSingleFrom requires a set with exactly one element.",
                vec![Value::List(vec![first.value.clone()].into())],
            )),
            // List.rsc: `<[t | <t,_> <- lst], [u | <_,u> <- lst]>` and the triple form.
            "unzip2" | "unzip3" if args.len() == 1 => {
                let arity = if name == "unzip2" { 2 } else { 3 };
                let fields = match element.unlabel() {
                    Type::Tuple(fields) if fields.len() == arity => {
                        fields.iter().map(|t| t.unlabel().clone()).collect()
                    }
                    Type::Void => vec![Type::Void; arity],
                    _ => return Err(self.extra_signature(span)),
                };
                let mut columns = vec![Vec::with_capacity(xs.len()); arity];
                for x in xs {
                    self.check(span)?;
                    let Value::Tuple(values) = x else {
                        return Err(self.extra_signature(span));
                    };
                    for (column, value) in columns.iter_mut().zip(values.iter()) {
                        column.push(value.clone());
                    }
                }
                Ok(extra_typed(
                    Value::Tuple(
                        columns
                            .into_iter()
                            .map(|c| Value::List(c.into()))
                            .collect::<Vec<_>>()
                            .into(),
                    ),
                    Type::Tuple(
                        fields
                            .into_iter()
                            .map(|t| Type::List(Shared::from(t)))
                            .collect(),
                    ),
                ))
            }
            _ => Err(self.extra_signature(span)),
        }
    }

    /// List.rsc `isSorted(l, less = bool (&T a, &T b) { return a < b; })`:
    /// `!any([*_, &T a, &T b, *_] := l, less(b, a))`.
    pub(super) fn is_sorted(
        &mut self,
        xs: &[Value],
        element: &Type,
        less: Option<&TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if let Some(less) = less {
            self.extra_bool_callback(less, &[element.clone(), element.clone()], span)?;
        }
        for pair in xs.windows(2) {
            self.check(span)?;
            let (a, b) = (
                extra_typed(pair[0].clone(), element.clone()),
                extra_typed(pair[1].clone(), element.clone()),
            );
            let out_of_order = match less {
                Some(less) => self.extra_predicate(less, vec![b, a], span)?,
                None => matches!(
                    self.binary_typed("<", b, a, span)?.value,
                    Value::Boolean(true)
                ),
            };
            if out_of_order {
                return Ok(TypedValue::plain(Value::Boolean(false)));
            }
        }
        Ok(TypedValue::plain(Value::Boolean(true)))
    }

    /// `isSorted` with the keyword argument `less`. Other library calls do not reach here.
    pub(super) fn collection_keyword_call(
        &mut self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let (qualification, name) = name
            .rsplit_once("::")
            .map_or((None, name), |(module, function)| (Some(module), function));
        if name != "isSorted"
            || keywords.is_empty()
            || !super::library::module_available("List", qualification, &self.session.imports)
        {
            return None;
        }
        Some((|| {
            require!(self, "List", "isSorted", span);
            let [TypedValue {
                value: Value::List(xs),
                ty,
            }] = args
            else {
                return Err(self.extra_signature(span));
            };
            let Type::List(element) = ty.unlabel() else {
                return Err(self.extra_signature(span));
            };
            if keywords.keys().any(|k| k != "less") {
                return Err(self.error(
                    span,
                    "UndeclaredKeywordParameter",
                    "isSorted declares only the keyword parameter less.",
                ));
            }
            self.is_sorted(xs, element, keywords.get("less"), span)
        })())
    }

    fn extra_signature(&self, span: Span) -> ExecutionError {
        self.error(
            span,
            "CallFailed",
            "The arguments do not match a supported collection signature.",
        )
    }

    fn extra_bool_callback(
        &self,
        function: &TypedValue,
        parameters: &[Type],
        span: Span,
    ) -> Result<(), ExecutionError> {
        let result = self.callback_type(function, parameters, span)?;
        if !matches!(result.unlabel(), Type::Bool) {
            return Err(self.extra_signature(span));
        }
        Ok(())
    }

    fn extra_predicate(
        &mut self,
        function: &TypedValue,
        args: Vec<TypedValue>,
        span: Span,
    ) -> Result<bool, ExecutionError> {
        self.check(span)?;
        match self.call(function.clone(), args, span)?.value {
            Value::Boolean(result) => Ok(result),
            _ => Err(self.extra_signature(span)),
        }
    }

    fn extra_sort(
        &mut self,
        xs: &[Value],
        element: &Type,
        callback: &TypedValue,
        span: Span,
    ) -> Result<Vec<Value>, ExecutionError> {
        if let Some(first) = xs.first() {
            if self.extra_predicate(
                callback,
                vec![
                    extra_typed(first.clone(), element.clone()),
                    extra_typed(first.clone(), element.clone()),
                ],
                span,
            )? {
                return Err(self.runtime_error(
                    span,
                    "IllegalArgument",
                    "A sorting comparator must not compare a value as less than itself.",
                    vec![
                        callback.value.clone(),
                        Value::String(
                            "A sorting comparator must not compare a value as less than itself."
                                .into(),
                        ),
                    ],
                ));
            }
        }
        self.extra_sort_by(xs, span, |e, a, b| {
            e.extra_predicate(
                callback,
                vec![
                    extra_typed(a.clone(), element.clone()),
                    extra_typed(b.clone(), element.clone()),
                ],
                span,
            )
        })
    }

    /// A stable merge sort. `less(a, b)` can fail or interrupt evaluation.
    fn extra_sort_by(
        &mut self,
        xs: &[Value],
        span: Span,
        mut less: impl FnMut(&mut Self, &Value, &Value) -> Result<bool, ExecutionError>,
    ) -> Result<Vec<Value>, ExecutionError> {
        let mut values = xs.to_vec();
        let mut width = 1;
        while width < values.len() {
            self.check(span)?;
            let mut next = Vec::new();
            for start in (0..values.len()).step_by(width.saturating_mul(2)) {
                let middle = (start + width).min(values.len());
                let end = middle.saturating_add(width).min(values.len());
                let (mut i, mut j) = (start, middle);
                while i < middle || j < end {
                    self.check(span)?;
                    let take_right = if i == middle {
                        true
                    } else if j == end {
                        false
                    } else {
                        less(self, &values[j], &values[i])?
                    };
                    if take_right {
                        next.push(values[j].clone());
                        j += 1;
                    } else {
                        next.push(values[i].clone());
                        i += 1;
                    }
                }
            }
            values = next;
            width = width.saturating_mul(2);
        }
        Ok(values)
    }
}
