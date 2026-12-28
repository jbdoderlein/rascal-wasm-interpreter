"""Split the code of a Wasm file by function, by kind of instruction, and by callee.

Usage: wasm_size.py FILE.wasm [NUMBER]
The file needs its names: build it with CARGO_PROFILE_RELEASE_STRIP=debuginfo.
NUMBER is the length of the lists.
"""
import collections
import pathlib
import re
import sys

data = pathlib.Path(sys.argv[1]).read_bytes()
limit = int(sys.argv[2]) if len(sys.argv) > 2 else 40


def number(at):
    result = shift = 0
    while True:
        byte = data[at]
        at += 1
        result |= (byte & 127) << shift
        shift += 7
        if byte < 128:
            return result, at


def text(at):
    length, at = number(at)
    return data[at:at + length].decode(), at + length


def sections():
    at = 8
    while at < len(data):
        kind = data[at]
        size, at = number(at + 1)
        yield kind, at, at + size
        at += size


def skip(at):
    while data[at] > 127:
        at += 1
    return at + 1


def instructions(at, end):
    """The opcode, the first operand of a call, and the size of each instruction."""
    while at < end:
        start, op, operand = at, data[at], None
        at += 1
        if op in (0x02, 0x03, 0x04, 0x0C, 0x0D, 0x20, 0x21, 0x22, 0x23, 0x24, 0x41, 0x42, 0xD0, 0xD2,
                  0x25, 0x26, 0x3F, 0x40):
            at = skip(at)
        elif op == 0x10:
            operand, at = number(at)
        elif op == 0x11 or 0x28 <= op <= 0x3E:
            at = skip(skip(at))
        elif op == 0x0E:
            count, at = number(at)
            for _ in range(count + 1):
                at = skip(at)
        elif op == 0x43:
            at += 4
        elif op == 0x44:
            at += 8
        elif op == 0x1C:
            count, at = number(at)
            at += count
        elif op == 0xFC:
            code, at = number(at)
            op = 0xFC00 + code
            for _ in range({8: 2, 9: 1, 10: 2, 11: 1, 12: 2, 13: 1, 14: 2}.get(code, 1 if code > 14 else 0)):
                at = skip(at)
        elif op >= 0xC5:
            sys.exit(f"Unknown instruction {op:#x} at {start}")
        yield op, operand, at - start


def kind(op):
    if 0x20 <= op <= 0x24:
        return "local variables"
    if 0x28 <= op <= 0x35:
        return "loads"
    if 0x36 <= op <= 0x3E:
        return "stores"
    if 0x41 <= op <= 0x44:
        return "constants"
    if op in (0x10, 0x11):
        return "calls"
    if op <= 0x0F:
        return "control"
    if op >= 0xFC00:
        return "memory copies"
    return "other operations"


def readable(name):
    """The name without the encoding and without the hash of the Rust compiler."""
    parts, at = [], 3
    while name.startswith("_ZN") and (found := re.match(r"\d+", name[at:])):
        at += found.end()
        parts.append(name[at:at + int(found[0])])
        at += int(found[0])
    name = "::".join(parts[:-1]) or name
    name = re.sub(r"\$u([0-9a-f]+)\$", lambda code: chr(int(code[1], 16)), name)
    for code, sign in (("$LT$", "<"), ("$GT$", ">"), ("$RF$", "&"), ("$BP$", "*"), ("$LP$", "("),
                       ("$RP$", ")"), ("$C$", ","), ("..", "::")):
        name = name.replace(code, sign)
    return name


def group(name):
    if "compiled::generated::" in name:
        return "generated, closures" if "{{closure}}" in name else "generated, functions"
    if "drop_in_place" in name:
        return "removal of values"
    found = re.search(r"rascal_wasm_interpreter::(\w+)(?:::(\w+))?", name)
    if found:
        return "runtime, " + "::".join(filter(None, found.groups()[:1 if found[1] != "session" else 2]))
    return "libraries"


imports, codes, names = 0, [], {}
parts = collections.Counter()
KINDS = ["custom", "type", "import", "function", "table", "memory", "global", "export", "start",
         "element", "code", "data", "data count"]
for section, start, end in sections():
    label = KINDS[section]
    at = start
    if section == 0:
        custom, at = text(at)
        label += " " + custom
        while custom == "name" and at < end:
            part = data[at]
            size, at = number(at + 1)
            if part == 1:
                count, item = number(at)
                for _ in range(count):
                    index, item = number(item)
                    names[index], item = text(item)
                    names[index] = readable(names[index])
            at += size
    elif section == 2:
        count, at = number(at)
        for _ in range(count):
            _, at = text(at)
            _, at = text(at)
            assert data[at] == 0, "Only functions are imports."
            _, at = number(at + 1)
            imports += 1
    elif section == 10:
        count, at = number(at)
        for _ in range(count):
            size, at = number(at)
            codes.append((at, at + size))
            at += size
    parts[label] += end - start
print("Sections, bytes")
for label, size in parts.most_common():
    print(f"{size:12,}  {label}")

groups, group_counts, sizes = collections.Counter(), collections.Counter(), {}
kinds = collections.Counter()
callees = collections.Counter()
for index, (start, end) in enumerate(codes, imports):
    name = names.get(index, "?")
    sizes[index] = end - start
    label = group(name)
    groups[label] += end - start
    group_counts[label] += 1
    if not label.startswith("generated"):
        continue
    count, at = number(start)
    for _ in range(count):
        _, at = number(at)
        at += 1
    for op, callee, size in instructions(at, end):
        kinds[kind(op)] += size
        if callee is not None:
            callees[callee] += 1
print("\nFunctions: bytes, number, group")
for label, size in groups.most_common(limit):
    print(f"{size:12,} {group_counts[label]:7,}  {label}")
print("\nGenerated code: bytes, kind of instruction")
for label, size in kinds.most_common():
    print(f"{size:12,}  {label}")
print("\nCalls in the generated code: number, size of the callee, callee")
for callee, count in callees.most_common(limit):
    print(f"{count:9,} {sizes.get(callee, 0):9,}  {names.get(callee, callee)[:150]}")
print("\nLargest functions")
for index in sorted(sizes, key=sizes.get, reverse=True)[:limit]:
    print(f"{sizes[index]:9,}  {names.get(index, index)[:150]}")
