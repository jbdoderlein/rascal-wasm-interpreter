//! Native bodies use the ordinary function frame. Reference: Prelude.shortestPathPair.
use super::*;
use crate::command::PatternKind;
use crate::ide_services::IdeService;
use crate::semver::{SemVerError, SemVerNative};
use crate::standard_library::{contains, require};
use crate::standard_native::NativeBinding;

impl Evaluator<'_> {
    pub(super) fn native_function_body(
        &mut self,
        function: &Function,
        binding: NativeBinding,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let mut arguments = Vec::with_capacity(function.parameters.len());
        for parameter in &function.parameters {
            self.check(span)?;
            let PatternKind::Typed(_, name) = &parameter.pattern.kind else {
                unreachable!("Native declarations have named typed parameters.")
            };
            let value = self.lookup(*name).ok_or_else(|| {
                self.error(
                    span,
                    "UndeclaredVariable",
                    "A bound native argument is missing.",
                )
            })?;
            arguments.push(TypedValue {
                value: value.value.clone(),
                ty: value.ty.clone(),
            });
        }
        let name = function
            .name
            .as_deref()
            .expect("Native functions are named.");
        match binding {
            NativeBinding::ParseErrorRecovery(operation) => {
                require!(self, "util::ParseErrorRecovery", name, span);
                self.parse_error_recovery(operation, &arguments[0].value, span)
            }
            NativeBinding::HtmlIo(_) => Err(self.error(
                span,
                "UnsupportedOperation",
                format!("lang::html::IO::{name} is unavailable in this runtime."),
            )),
            NativeBinding::DateTime(operation) => {
                require!(self, "DateTime", name, span);
                self.datetime_function(operation, name, &arguments, span)
            }
            NativeBinding::IdeService(operation) => {
                require!(self, "util::IDEServices", name, span);
                self.ide_service(operation, &arguments[0].value, span)
            }
            NativeBinding::SemVer(SemVerNative::Version) => {
                require!(self, "util::SemVer", name, span);
                // VersionInfo.java in the pinned source build provides these constants.
                Ok(TypedValue::plain(Value::String("0.0.0".into())))
            }
            NativeBinding::SemVer(SemVerNative::JavaVersion) => Err(self.error(
                span,
                "UnsupportedOperation",
                "The Rust runtime has no Java runtime version.",
            )),
            NativeBinding::SemVer(operation) => {
                require!(self, "util::SemVer", name, span);
                let [Value::String(left), Value::String(right)] =
                    [&arguments[0].value, &arguments[1].value]
                else {
                    unreachable!("Version bindings have string parameters.");
                };
                let result = operation.test(left, right).map_err(|error| {
                    let input = match error {
                        SemVerError::InvalidLeft => left,
                        SemVerError::InvalidRight => right,
                        SemVerError::PrereleaseOverflow => {
                            return self.error(span, "UnsupportedOperation", "The numeric prerelease identifier is outside the JVM integer range.");
                        }
                    };
                    self.runtime_error(
                        span,
                        "IllegalArgument",
                        "Invalid semantic version or range.",
                        vec![Value::String(input.clone()), Value::String(String::new())],
                    )
                })?;
                Ok(TypedValue::plain(Value::Boolean(result)))
            }
            NativeBinding::Location(operation) => {
                require!(self, "Location", name, span);
                let locations = arguments
                    .iter()
                    .map(|argument| match &argument.value {
                        Value::Location(location) => location.as_ref(),
                        _ => unreachable!("Location bindings have typed loc parameters."),
                    })
                    .collect::<Vec<_>>();
                operation
                    .execute(locations[0], locations.get(1).copied())
                    .map(TypedValue::plain)
                    .map_err(|error| self.error(span, error.kind, error.message))
            }
            NativeBinding::Reflective(operation) => {
                require!(self, "util::Reflective", name, span);
                self.reflective_function(operation, name, &arguments, span)
            }
            // The headless reference monitor ignores events and returns zero work.
            NativeBinding::Monitor(operation) => {
                require!(self, "util::Monitor", name, span);
                Ok(TypedValue::plain(
                    if operation == crate::monitor::Monitor::End {
                        Value::Integer(0.into())
                    } else {
                        Value::Void
                    },
                ))
            }
            NativeBinding::Benchmark(operation) => {
                require!(self, "util::Benchmark", name, span);
                operation
                    .execute()
                    .map(|value| TypedValue::plain(Value::Integer(value.into())))
                    .map_err(|(kind, message)| self.error(span, kind, message))
            }
            NativeBinding::TypeOf => {
                require!(self, "Type", name, span);
                Ok(TypedValue {
                    value: self.dynamic_symbol(&arguments[0].value, span)?,
                    ty: Type::Named("Symbol".into()),
                })
            }
            NativeBinding::IsEmpty => {
                let (module, empty) = match &arguments[0].value {
                    Value::List(items) => ("List", items.is_empty()),
                    Value::Set(items) => ("Set", items.is_empty()),
                    Value::Map(items) => ("Map", items.is_empty()),
                    Value::String(text) => ("String", text.is_empty()),
                    _ => unreachable!("The isEmpty binding receives a collection or a string."),
                };
                if !contains(module, name) {
                    return Err(self.not_linked(module, name, span));
                }
                Ok(TypedValue::plain(Value::Boolean(empty)))
            }
            NativeBinding::CollectionDelete => self.library_call("delete", arguments, span),
            NativeBinding::CollectionSplit => self.library_call("split", arguments, span),
            NativeBinding::MathMinMax => self
                .math_call(Some("util::Math"), name, &arguments, span)
                .expect("The Math import supplies this function."),
            NativeBinding::RelationIndex | NativeBinding::ListRelationIndex => {
                if binding == NativeBinding::RelationIndex {
                    require!(self, "Relation", name, span);
                } else {
                    require!(self, "ListRelation", name, span);
                }
                let (Value::List(rows) | Value::Set(rows)) = &arguments[0].value else {
                    unreachable!("The index binding receives a relation.")
                };
                self.relation_index(rows, span).map(TypedValue::plain)
            }
            NativeBinding::MapProjection => self.library_call(name, arguments, span),
            NativeBinding::ListIndex => self.library_call("index", arguments, span),
            NativeBinding::StructuralEquality => {
                require!(self, "lang::rascalcore::check::AType", name, span);
                arguments[0]
                    .value
                    .equal(&arguments[1].value)
                    .map(|equal| TypedValue::plain(Value::Boolean(equal)))
                    .map_err(|message| self.semantic(message, span))
            }
            NativeBinding::ReadManifest => {
                require!(self, "lang::manifest::IO", name, span);
                let Value::Location(location) = &arguments[0].value else {
                    unreachable!("Manifest binding takes a location.");
                };
                self.read_manifest(location, span)
            }
            NativeBinding::MessageWrite => {
                require!(self, "Message", name, span);
                self.message_write(&arguments, span)
            }
            NativeBinding::GraphShortestPathPair => {
                require!(self, "analysis::graphs::Graph", name, span);
                self.graph_shortest_path(&arguments, span)
            }
            NativeBinding::Uuid | NativeBinding::UuidInteger => {
                require!(self, "util::UUID", name, span);
                let bytes = crate::entropy::uuid_bytes().map_err(|message| {
                    self.runtime_error(span, "IO", &message, vec![Value::String(message.clone())])
                })?;
                if binding == NativeBinding::UuidInteger {
                    return Ok(TypedValue::plain(Value::Integer(
                        BigInt::from_signed_bytes_be(&bytes).into(),
                    )));
                }
                let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
                let uri = format!(
                    "uuid://{}-{}-{}-{}-{}",
                    &hex[..8],
                    &hex[8..12],
                    &hex[12..16],
                    &hex[16..20],
                    &hex[20..]
                );
                let location = crate::location::SourceLocationValue::parse(&uri)
                    .map_err(|error| self.error(span, error.kind, error.message))?;
                Ok(TypedValue::plain(Value::Location(location.into())))
            }
        }
    }

    fn ide_service(
        &mut self,
        operation: IdeService,
        argument: &Value,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        match operation {
            IdeService::Browse => self
                .output
                .push_str("Desktop not supported, cannot open browser\n"),
            IdeService::Edit => self
                .output
                .push_str("Desktop not supported, cannot open editor\n"),
            IdeService::Message => {
                let reported = self.format_messages(std::slice::from_ref(argument), None, span)?;
                self.output.push_str(&reported);
            }
            IdeService::RegisterDiagnostics => {
                let Value::List(messages) = argument else {
                    unreachable!("Diagnostic registration takes a list.");
                };
                let reported = self.format_messages(messages, None, span)?;
                self.output.push_str(&reported);
            }
            IdeService::UnregisterDiagnostics => {}
            IdeService::ApplyEdits if matches!(argument, Value::List(edits) if edits.is_empty()) => {
            }
            IdeService::ApplyEdits | IdeService::InteractiveContent => {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "This IDE service requires an editor or content host.",
                ));
            }
        }
        Ok(TypedValue::plain(Value::Void))
    }

    fn graph_shortest_path(
        &self,
        args: &[TypedValue],
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let [graph, from, to] = args else {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "The bound native argument count does not match its registered signature.",
            ));
        };
        let Value::Set(rows) = &graph.value else {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "The bound native graph argument is not a relation.",
            ));
        };
        if !matches!(graph.ty.unlabel(),Type::Set(element) if matches!(element.unlabel(),Type::Tuple(fields) if fields.len()==2))
        {
            return Err(self.error(
                span,
                "UnsupportedOperation",
                "The bound native graph type does not match its registered signature.",
            ));
        }
        // Since #3005 the reference queue has a capacity of at least one, so an empty graph is valid input.
        if rows.len() > 100_000 {
            return Err(self.error(span, "ResourceLimit", "The graph edge limit was reached."));
        }
        let mut nodes = vec![];
        let mut edges = Vec::with_capacity(rows.len());
        for row in rows {
            self.check(span)?;
            let Value::Tuple(row) = row else {
                return Err(self.error(
                    span,
                    "UnsupportedOperation",
                    "The bound graph contains a non-tuple row.",
                ));
            };
            if row.len() != 2 {
                return Err(self.error(span, "Arity", "The graph requires two fields."));
            }
            let a = self.native_graph_node(&mut nodes, &row[0], span)?;
            let b = self.native_graph_node(&mut nodes, &row[1], span)?;
            edges.push((a, b));
        }
        let start = self.native_graph_node(&mut nodes, &from.value, span)?;
        let target = self.native_graph_node(&mut nodes, &to.value, span)?;
        let mut adjacency = vec![vec![]; nodes.len()];
        for (a, b) in edges {
            adjacency[a].push(b);
        }
        let mut distance = vec![usize::MAX; nodes.len()];
        let mut predecessor = vec![None; nodes.len()];
        let mut pending = vec![start];
        distance[start] = 0;
        let mut cursor = 0;
        while cursor < pending.len() {
            self.check(span)?;
            let current = pending[cursor];
            cursor += 1;
            if current == target {
                let mut path = vec![nodes[current].clone()];
                let mut current = current;
                while current != start {
                    self.check(span)?;
                    current =
                        predecessor[current].expect("A visited graph node has a predecessor.");
                    path.push(nodes[current].clone());
                }
                path.reverse();
                return Ok(TypedValue::plain(Value::List(path.into())));
            }
            for &next in &adjacency[current] {
                self.check(span)?;
                // Prelude uses 10000 as its initial distance. Paths of that length are not relaxed.
                if distance[next] == usize::MAX && distance[current] + 1 < 10_000 {
                    distance[next] = distance[current] + 1;
                    predecessor[next] = Some(current);
                    pending.push(next);
                }
            }
        }
        Ok(TypedValue::plain(Value::List(vec![].into())))
    }

    fn native_graph_node(
        &self,
        nodes: &mut Vec<Value>,
        value: &Value,
        span: Span,
    ) -> Result<usize, ExecutionError> {
        for (index, node) in nodes.iter().enumerate() {
            self.check(span)?;
            if node.equal(value).map_err(|m| self.semantic(m, span))? {
                return Ok(index);
            }
        }
        nodes.push(value.clone());
        Ok(nodes.len() - 1)
    }
    /// Prelude.indexIterable groups binary relation rows by their first element.
    pub(super) fn relation_index(
        &self,
        rows: &[Value],
        span: Span,
    ) -> Result<Value, ExecutionError> {
        let mut result = crate::entries::Entries::default();
        for row in rows {
            self.check(span)?;
            let Value::Tuple(row) = row else {
                return Err(self.error(span, "UnexpectedType", "index requires tuple rows."));
            };
            let [key, value] = row.as_slice() else {
                return Err(self.error(span, "UnexpectedType", "index requires two columns."));
            };
            if let Some(index) = result.find(key).map_err(|m| self.semantic(m, span))? {
                let Value::Set(values) = result.value_mut(index) else {
                    unreachable!("The index stores sets of range values.")
                };
                if !values.holds(value).map_err(|m| self.semantic(m, span))? {
                    values.push(value.clone());
                }
            } else {
                result.push_new((key.clone(), Value::Set(vec![value.clone()].into())));
            }
        }
        Ok(Value::Map(result.into()))
    }
}
