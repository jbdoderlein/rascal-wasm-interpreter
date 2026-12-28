"""Split the cost of values and types by operation and by caller. See README.md.

Usage: values.py CALLGRIND_FILE[-BASE-FILE] [N]                 costs by operation
       values.py CALLGRIND_FILE[-BASE-FILE] self [N]            costs by function
       values.py CALLGRIND_FILE[-BASE-FILE] calls PATTERN [N]   callers and counts
       values.py CALLGRIND_FILE[-BASE-FILE] owners PATTERN [N]  the operations that cause the calls
With `-BASE-FILE`, the numbers are the difference between the two files.
"""
import re
import sys
from collections import defaultdict

KINDS = [
    ("allocation", r"^(malloc|free|calloc|realloc|_int_\w+|malloc_consolidate|unlink_chunk\S*|sysmalloc|cfree|tcache\w*|__rdl\w*|__rust_\w*alloc\w*|\S*__rustc\S*alloc\S*|alloc::alloc\S*|\S*handle_alloc\S*|\S*RawVec\S*|\S*raw_vec\S*)"),
    ("copy of bytes", r"memcpy|memmove|memset"),
    ("comparison of bytes", r"memcmp|bcmp"),
    ("removal of types", r"drop_in_place<.*(Type|SyntaxType)>|Arc<.*Type.*drop_slow"),
    ("removal of values", r"drop_in_place|drop_slow|::drop$|Drop>"),
    ("copy of types", r"(Type|SyntaxType) as core::clone::Clone|<Type.*clone"),
    ("copy of values", r"::clone$|Clone>|to_vec|to_owned"),
    ("comparison", r"PartialEq|::eq$|::equal|equal_values|callable_equal|::cmp$|PartialOrd"),
    ("types of values", r"Value::ty$|element_type|Type::lub|::lub$|is_subtype_of|join_fields|::glb$|intersects|Value::matches|::matches$|matches_in|function_is_subtype"),
    ("hashes and indexes", r"hash|Hash|Index::|Indexed|entries::"),
    ("names", r"name::Name|Mutex"),
]


def short(name):
    return re.sub(r"'\d+$", "", name.replace("rascal_wasm_interpreter::", ""))


def load(path):
    names, own, calls = {}, defaultdict(int), defaultdict(lambda: [0, 0])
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


def kind(function):
    return next((k for k, pattern in KINDS if re.search(pattern, function)), None)


files = sys.argv[1].split("-BASE-")
own, calls = load(files[0])
if len(files) > 1:
    base_own, base_calls = load(files[1])
    for function, cost in base_own.items():
        own[function] -= cost
    for call, (count, cost) in base_calls.items():
        calls[call][0] -= count
        calls[call][1] -= cost
total = sum(own.values())
command = sys.argv[2] if len(sys.argv) > 2 else "40"
limit = int(sys.argv[-1]) if sys.argv[-1].isdigit() else 40
if command.isdigit():
    print(f"{total / 1e6:.1f} million instructions")
    costs = defaultdict(int)
    for function, cost in own.items():
        costs[kind(function) or "other"] += cost
    for name, cost in sorted(costs.items(), key=lambda x: -x[1]):
        print(f"{100 * cost / total:6.1f} %  {name}")
elif command == "self":
    counts = defaultdict(int)
    for (_, callee), (count, _) in calls.items():
        counts[callee] += count
    for function, cost in sorted(own.items(), key=lambda x: -x[1])[:limit]:
        print(f"{100 * cost / total:6.2f} % {counts[function]:10}  {kind(function) or '-':20}  {function[:130]}")
elif command == "calls":
    pattern = re.compile(sys.argv[3])
    found = [(e, c) for e, c in calls.items() if pattern.search(e[1]) and e[0] != e[1]]
    for (caller, callee), (count, cost) in sorted(found, key=lambda x: -x[1][1])[:limit]:
        print(f"{100 * cost / total:6.2f} % {count:10}  {caller[:100]}  ->  {callee[:80]}")
else:
    # Give the calls of small functions to the functions that call these.
    pattern = re.compile(sys.argv[3])
    into = defaultdict(dict)
    for (caller, callee), (count, _) in calls.items():
        if caller != callee and count > 0:
            into[callee][caller] = count
    result, pending = defaultdict(float), defaultdict(float)
    for callee in into:
        if pattern.search(callee):
            for caller, count in into[callee].items():
                if not pattern.search(caller):
                    pending[caller] += count
    for _ in range(40):
        following = defaultdict(float)
        for function, count in pending.items():
            callers = into[function]
            if not kind(function) and not re.search(r"^(core|alloc|std|hashbrown|vecmap|shared|<)", function) or not callers:
                result[function] += count
                continue
            whole = sum(callers.values())
            for caller, part in callers.items():
                following[caller] += count * part / whole
        pending = {f: c for f, c in following.items() if c > 1}
    whole = sum(result.values())
    print(f"{whole:.0f} calls")
    for function, count in sorted(result.items(), key=lambda x: -x[1])[:limit]:
        print(f"{100 * count / whole:6.2f} % {count:12.0f}  {function[:130]}")
