"""Split the costs of an application by runtime operation. See README.md.

Usage: costs.py CALLGRIND_FILE [EVENTS]            costs by operation
       costs.py CALLGRIND_FILE self [N]            costs by function
       costs.py CALLGRIND_FILE callers PATTERN [N]
       costs.py CALLGRIND_FILE callees PATTERN [N]
"""
import re, sys
from collections import defaultdict

# The first pattern that matches a function selects its operation. A function without an
# operation, for example `malloc`, gives its cost to its callers.
OPERATIONS = [
    ("compilation of regular expressions", r"regex::(Program::compile|compile_nfa|Expansion)|regex_syntax|thompson::(compiler|builder|map|range_trie|nfa|literal)|SpecFromElem"),
    ("search with regular expressions", r"session::regex|regex_automata"),
    ("scope collection", r"Scopes::(collect|remove_unreachable)"),
    ("compiled Rascal code", r"compiled::generated::"),
    ("resolution of patterns", r"resolved_pattern|resolve_pattern|is_single|fixed_names|scope_root"),
    ("pattern match", r"match_|matching|Matcher|patterns::|enumeration|dynamic_matches|Bound|compiled::Match"),
    ("keyword defaults", r"keyword_default"),
    ("field access", r"^fields::|field_result|session::Evaluator::(field|has_field)"),
    ("constructors", r"Evaluator>::construct|constructor_alternative"),
    ("type names", r"resolve_type|check_type_visibility|declared_type"),
    ("dispatch of library functions", r"call_builtin|library::|module_available|builtin_name|library_call|collection_keyword_call|make_node_call|math_call|text_library|content_call|content::(callable_type|exports)|call_native"),
    ("names", r"resolve_name|::callee$|::global$|imported_function|exporters|check_import_collision|exported_binding|find_kind|Scopes::lookup|root_without|read_name_binding|accepts_compiled"),
    ("calls", r"call_alternative|::invoke$|call_with_keywords|prepare_function_arguments|call_direct|check_function_result|bind_keywords|restore_call|check_stack|::argument$|environment_for_scope|replace_environment|is_direct|::finish$|no_alternative|different_constructor"),
    ("operators and indexes", r"binary|index_typed|slice|number_operand|numeric|^collections::|unary|relation_|subscript"),
    ("assignments", r"assign|append_local|declared$|introduced|insert_text|declare_variables"),
    ("closures and scopes", r"lambda_expression|make_function|Scopes::(allocate|release)|::enter$|::leave$|::give$|::take$|declare_function"),
    ("collections", r"Collector|required_value"),
]


def short(name):
    return re.sub(r"'\d+$", "", name.replace("rascal_wasm_interpreter::", ""))


def load(path):
    names, own = {}, defaultdict(int)
    calls = defaultdict(lambda: [0, 0])
    function = callee = count = None

    def name(text):
        number, _, rest = text.partition(" ")
        if rest:
            names[number] = short(rest)
        return names[number]

    for line in open(path, errors="replace"):
        line = line.rstrip()
        if line.startswith("fn="):
            function = name(line[3:])
        elif line.startswith("cfn="):
            callee = name(line[4:])
        elif line.startswith("calls="):
            count = int(line[6:].split()[0])
        elif line and line[0] in "0123456789+-*":
            cost = int((line.split() + ["0"])[1])
            if count is None:
                own[function] += cost
            else:
                call = calls[function, callee]
                call[0] += count
                call[1] += cost
                count = None
    return own, calls


def operations(own, calls):
    callers = defaultdict(dict)
    for (caller, callee), (_, cost) in calls.items():
        if caller != callee:
            callers[callee][caller] = cost
    selected = {}

    def operation(function):
        if function not in selected:
            found = (o for o, pattern in OPERATIONS if re.search(pattern, function))
            selected[function] = next(found, None)
        return selected[function]

    costs, pending = defaultdict(float), dict(own)
    for _ in range(60):
        following = defaultdict(float)
        for function, cost in pending.items():
            total = sum(callers[function].values())
            if operation(function) or not total:
                costs[operation(function) or "other"] += cost
                continue
            for caller, part in callers[function].items():
                following[caller] += cost * part / total
        pending = {f: c for f, c in following.items() if c > 1}
    return costs


own, calls = load(sys.argv[1])
total = sum(own.values())
command = sys.argv[2] if len(sys.argv) > 2 else "200"
limit = int(sys.argv[-1]) if len(sys.argv) > 3 and sys.argv[-1].isdigit() else 40
if command.isdigit():
    print(f"{total / int(command) / 1e6:.3f} million instructions for each event")
    for operation, cost in sorted(operations(own, calls).items(), key=lambda x: -x[1]):
        print(f"{100 * cost / total:6.1f} %  {operation}")
elif command == "self":
    counts = defaultdict(int)
    for (_, callee), (count, _) in calls.items():
        counts[callee] += count
    for function, cost in sorted(own.items(), key=lambda x: -x[1])[:limit]:
        print(f"{100 * cost / total:6.2f} % {counts[function]:10} calls  {function[:140]}")
else:
    pattern, side = re.compile(sys.argv[3]), command == "callers"
    found = [(e, c) for e, c in calls.items() if pattern.search(e[side]) and e[0] != e[1]]
    for (caller, callee), (count, cost) in sorted(found, key=lambda x: -x[1][1])[:limit]:
        print(f"{100 * cost / total:6.2f} % {count:10}  {caller[:90]}  ->  {callee[:80]}")
