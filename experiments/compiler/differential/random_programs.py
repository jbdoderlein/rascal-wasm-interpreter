#!/usr/bin/env python3
"""Write modules with random functions for `run.py`.

Use: random_programs.py DIRECTORY SEED [MODULES]

Each function uses statements and expressions that change local variables, print, fail,
throw, or have more than one solution. Closures and nested functions share variables.
Some closures run after the call that makes them. Half of the functions are loose: they
use one name for more than one variable, and read names of other blocks. The same seed
gives the same modules.
"""
import random
import sys
from pathlib import Path

HEADER = """module {name}
import IO;
import List;
import String;
data T = leaf(int v) | pair(T l, T r) | named(str s, int w = 1);
int say(int x) {{ print("<x>;"); return x; }}
bool yes(bool b) {{ print(b ? "y" : "n"); return b; }}
&A same(&A x) = x;
int pick(0) = 10;
int pick(int n) {{ if (n > 3) fail; return n; }}
default int pick(int n) = -n;
list[int()] kept = [];
void keep(int() f) {{ kept += [f]; }}
list[value] flush() {{ fs = kept; kept = []; return [run(f) | f <- fs]; }}
value run(int() f) {{ try return f(); catch value v: return "error"; }}
int size0(list[value] l) = (0 | it + 1 | _ <- l);
int small(int n) = n % 1000;
str small(str s) = size(s) > 50 ? "bc" : s;
list[int] small(list[int] l) = [small(n) | n <- (size(l) > 8 ? l[..3] : l)];
map[int,int] small(map[int,int] m) = (k : small(m[k]) | k <- m);
T small(T t) = (0 | it + 1 | /T _ := t) > 30 ? leaf(3) : visit (t) {{ case int n => small(n) case str s => small(s) }};
default value small(value v) = v;
public T t0 = pair(leaf(1), pair(named("a"), leaf(2)));
"""
TYPES = ["int", "bool", "str", "list[int]", "T", "map[int,int]"]


class Function:
    def __init__(self, r):
        self.r, self.count, self.lines = r, 0, []
        self.loose = r.random() < 0.5
        self.named, self.labels = {}, []

    def name(self, ty=None):
        """A new name. In a loose function, it can be the name of another variable."""
        names = self.named.setdefault(ty, [])
        if ty and names and self.loose and self.r.random() < 0.3:
            return self.r.choice(names)
        self.count += 1
        names.append(f"v{self.count}")
        return names[-1]

    def variable(self, ty, scope):
        names = [n for n, t in scope.items() if t == ty]
        if self.loose and self.r.random() < 0.04:
            names = self.named.get(ty, names)
        return self.r.choice(names) if names else None

    def target(self, ty, scope):
        """A variable for an assignment. `it` is a keyword."""
        return self.variable(ty, {n: t for n, t in scope.items() if n != "it"})

    def expression(self, ty, scope, depth):
        r, e = self.r, lambda t: self.expression(t, scope, depth - 1)
        name = self.variable(ty, scope)
        if name and r.random() < (0.35 if depth > 0 else 0.8):
            return name
        if depth <= 0:
            return {"int": str(r.randint(0, 5)), "bool": r.choice(["true", "false"]),
                    "str": r.choice(['"a"', '"bc"', '""']), "list[int]": r.choice(["[]", "[1,2,3]", "[2]"]),
                    "T": r.choice(["leaf(1)", "t0", 'named("b")']), "map[int,int]": r.choice(["()", "(1:2,2:0)"])}[ty]
        fresh = self.name("int")
        inner = scope | {fresh: "int"}
        total = lambda t: self.expression(t, inner | {"it": "int"}, depth - 1)
        i = lambda t: self.expression(t, inner, depth - 1)
        choices = {
            "int": [
                lambda: f"({e('int')} {r.choice('+-*')} {e('int')})", lambda: f"say({e('int')})",
                lambda: f"pick({e('int')})", lambda: f"same({e('int')})", lambda: f"size0({e('list[int]')})",
                lambda: f"({e('bool')} ? {e('int')} : {e('int')})",
                lambda: f"({e('list[int]')}[{e('int')}] ? {e('int')})",
                lambda: f"({e('map[int,int]')}[{e('int')}] ? {e('int')})",
                lambda: f"{e('list[int]')}[{e('int')}]", lambda: f"({e('T')}).v",
                lambda: f"(0 | it + {i('int')} | {fresh} <- {e('list[int]')})",
                lambda: f"({e('int')} / {e('int')})",
                lambda: f"({e('int')} ? {e('int')})",
                lambda: f"(0 | it + {total('int')} | {fresh} <- {e('list[int]')}, {total('bool')})",
                lambda: self.statements("int", scope),
            ],
            "bool": [
                lambda: f"({e('int')} {r.choice(['<', '<=', '>', '==', '!='])} {e('int')})", lambda: f"yes({e('bool')})",
                lambda: f"({e('bool')} && {e('bool')})", lambda: f"({e('bool')} || {e('bool')})",
                lambda: f"({e('bool')} ==> {e('bool')})", lambda: f"({e('bool')} <==> {e('bool')})",
                lambda: f"!{e('bool')}", lambda: f"({e('int')} in {e('list[int]')})", lambda: f"({e('T')} is leaf)",
                lambda: f"any(int {fresh} <- {e('list[int]')}, {i('bool')})",
                lambda: f"all(int {fresh} <- {e('list[int]')}, {i('bool')})",
                lambda: f"all({self.clauses(scope)[0]})", lambda: f"any({self.clauses(scope)[0]})",
                lambda: f"({self.condition(scope)[0]})", lambda: f"({self.condition(scope)[0]})",
                lambda: f"({e('list[int]')}[{e('int')}]?)", lambda: f"({e('int')})?",
                lambda: f"({e('T')} == {e('T')})", lambda: f"(leaf(int _) := {e('T')})",
            ],
            "str": [
                lambda: f'"<{e("int")}>-<{e("str")}>"', lambda: f"({e('str')} + {e('str')})",
                lambda: f'"<for ({fresh} <- {e("list[int]")}) {{>[<{i("int")}>]<}}>"',
                lambda: f'"<for ({fresh} <- {e("list[int]")}) {{>[<{self.statements("int", inner, True)}>]<}}>"',
                lambda: f'"<if ({e("bool")}) {{><{e("int")}><}} else {{>no<}}>"',
            ],
            "list[int]": [
                lambda: f"[{e('int')}, *{e('list[int]')}]", lambda: f"({e('list[int]')} + {e('list[int]')})",
                lambda: f"[{i('int')} | {fresh} <- {e('list[int]')}, {i('bool')}]",
                lambda: f"[{i('int')} | /leaf(int {fresh}) := {e('T')}]", lambda: f"[{e('int')} % 9..{e('int')} % 9]",
                lambda: f"[{i('int')} | [*_, int {fresh}, *_] := {e('list[int]')}]",
                lambda: f"{e('list[int]')}[{e('int')}..]",
            ],
            "T": [
                lambda: f"leaf({e('int')})", lambda: f"pair({e('T')}, {e('T')})",
                lambda: f"named({e('str')}, w = {e('int')})",
                lambda: f"visit ({e('T')}) {{ case leaf(int {fresh}) => leaf({i('int')}) when {i('bool')} }}",
            ],
            "map[int,int]": [
                lambda: f"({fresh} : {i('int')} | int {fresh} <- {e('list[int]')})",
                lambda: f"({e('int')} : {e('int')})",
            ],
        }
        function = self.variable("function", scope)
        if ty == "int" and function and r.random() < 0.5:
            return f"{function}({e('int')})"
        return r.choice(choices[ty])()

    def statements(self, ty, scope, loop=False):
        """A block as an expression."""
        lines, self.lines = self.lines, []
        self.statement(dict(scope), 0, 0, loop)
        # An expression in parentheses after a block is a call for the parser.
        target = f"{self.name(ty)} = " if self.lines and self.lines[-1].endswith("}") else ""
        self.put(0, f"{target}{self.expression(ty, scope, 1)};")
        text, self.lines = " ".join(self.lines), lines
        return f"{{ {text} }}"

    def clauses(self, scope):
        """Some conditions, and the variables that they bind."""
        text, names = self.condition(scope)
        tests = [self.expression("bool", scope | names, 1) for _ in range(self.r.randint(0, 2))]
        return ", ".join([text, *tests]), names

    def condition(self, scope):
        """A condition with patterns, and the variables that it binds."""
        r = self.r
        text, names = self.pattern(scope)
        if r.random() < 0.7:
            return text, names
        other, _ = self.pattern(scope)
        return r.choice([
            lambda: (f"({text}) || ({other})", names),
            lambda: (f"({text}) ==> ({other})", {}),
            lambda: (f"({text}) <==> ({other})", {}),
            lambda: (f"!({text})", {}),
            lambda: (f"(({text}) || ({other})) && {self.expression('bool', scope, 1)}", names),
            lambda: (f"({text}) && ({other})", names),
        ])()

    def pattern(self, scope):
        """A generator or match, and the variables that it binds."""
        r, a, b = self.r, self.name("int"), self.name("int")
        c, d, f, g = self.name("bool"), self.name("list[int]"), self.name("T"), self.name("str")
        e = lambda t: self.expression(t, scope, 1)
        return r.choice([
            lambda: (f"int {a} <- {e('list[int]')}", {a: "int"}),
            lambda: (f"[*list[int] {d}, int {b}, *_] := {e('list[int]')}", {d: "list[int]", b: "int"}),
            lambda: (f"pair(T {f}, _) := {e('T')}", {f: "T"}),
            lambda: (f"/<{g}:[a-c]>/ := {e('str')}", {g: "str"}),
            lambda: (f"int {a} !:= {e('int')}", {}),
            lambda: (f"[*_, {a}, *_, {a}, *_] := {e('list[int]')}", {a: "int"}),
            lambda: (f"/int {a} := {e('T')}", {a: "int"}),
            lambda: (f"<int {a}, bool {c}> := <{e('int')}, {e('bool')}>", {a: "int", c: "bool"}),
            lambda: (f"{a} <- {e('list[int]')}", {a: "int"}),
            lambda: (f"{a} := {e('int')}", {a: "int"}),
            lambda: (f"<{a}, {b}> <- [<{e('int')}, {e('int')}>, <{e('int')}, 2>]", {a: "int", b: "int"}),
            lambda: (f"{a} <- {e('list[int]')} && {b} <- {e('list[int]')}", {a: "int", b: "int"}),
            lambda: (e("bool"), {}),
        ])()

    def block(self, scope, indent, depth, loop, size=3):
        scope = dict(scope)
        for _ in range(self.r.randint(1, size)):
            self.statement(scope, indent, depth, loop)
        # Rascal has no empty block.
        self.put(indent, 'print(".");')

    def put(self, indent, text):
        self.lines.append("  " * indent + text)

    def label(self):
        """Start a statement that can have a label."""
        label = f"l{len(self.labels)}" if self.r.random() < 0.5 else "none"
        self.labels.append(label)
        return f"{label}: " if label != "none" else ""

    def assignment(self, scope, n):
        ty = self.r.choice(TYPES)
        name = self.target(ty, scope)
        if name:
            op = self.r.choice(["=", "+=", "-=", "*="] if ty == "int" else ["=", "+="] if ty in ("str", "list[int]") else ["="])
            self.put(n, f"{name} {op} {self.expression(ty, scope, 2)};")
            self.limit(ty, name, n)

    def limit(self, ty, name, n):
        """The code of an inner block can run many times, so a value must not grow."""
        if n != 1 and ty != "bool":
            self.put(n, f"{name} = small({name});")

    def statement(self, scope, n, depth, loop):
        r = self.r
        e = lambda t, d=2: self.expression(t, scope, d)
        ty = r.choice(TYPES)
        labels = [*self.labels, "none"]
        kind = r.choice(["declare", "declare", "infer", "assign", "assign", "print"]
                        + (["if", "if", "for", "while", "switch", "try", "visit", "do"] if depth > 0 else [])
                        + ["swap", "fail", "return", "throw", "element", "assert"]
                        + (["function", "closure", "closures", "keep", "recursive", "keyword", "later"] if depth > 0 else []) + (["break", "continue", "append"] if loop else []))
        if kind in ("fail", "return", "throw", "break", "continue") and r.random() < 0.6:
            kind = "print"
        if kind in ("declare", "infer"):
            name = self.name(ty)
            value = e(ty)
            self.put(n, f"{ty + ' ' if kind == 'declare' else ''}{name} = {value};")
            if kind == "infer":
                self.limit(ty, name, n)
            scope[name] = ty
        elif kind == "assign":
            self.assignment(scope, n)
        elif kind == "element":
            ty = r.choice(["list[int]", "map[int,int]"])
            name = self.target(ty, scope)
            if name:
                self.put(n, f"{name}[{e('int', 1)}] {r.choice(['=', '+=', '? 0 +=', '?='])} {e('int', 1)};")
                self.limit(ty, name, n)
        elif kind in ("function", "closure"):
            # The body can read and change the variables of the function.
            name, argument = self.name(), self.name("int")
            if kind == "function":
                self.put(n, f"int {name}(int {argument}) {{")
            else:
                self.put(n, f"int(int) {name} = int(int {argument}) {{")
            inner = scope | {argument: "int"}
            self.block(inner, n + 1, depth - 1, loop and r.random() < 0.5)
            self.put(n + 1, f"return {self.expression('int', inner, 1)};")
            self.put(n, "}" if kind == "function" else "};")
            scope[name] = "function"
        elif kind == "closures":
            name, item, call = self.name(), self.name(), self.name()
            inner = scope | {item: "int"}
            self.put(n, f"{name} = [int() {{ return {self.expression('int', inner, 1)}; }} | {item} <- {e('list[int]')}];")
            self.assignment(scope, n)
            self.put(n, f'println("<[{call}() | {call} <- {name}]>");')
        elif kind == "keep":
            self.put(n, "keep(int() {")
            self.block(scope, n + 1, depth - 1, False, 2)
            self.put(n + 1, f"return {e('int', 1)};")
            self.put(n, "});")
        elif kind == "recursive":
            name, argument = self.name(), self.name()
            inner = scope | {argument: "int"}
            self.put(n, f"int {name}(int {argument}) {{")
            self.put(n + 1, f"if ({argument} <= 0 || {argument} > 4) return {self.expression('int', inner, 1)};")
            # The body does not change the argument, so the recursion ends.
            self.block(scope, n + 1, depth - 1, False, 2)
            self.put(n + 1, f"return {name}({argument} - 1) + {self.expression('int', inner, 1)};")
            self.put(n, "}")
            self.put(n, f'println("<{name}(3)>");')
        elif kind == "keyword":
            name, argument, option = self.name(), self.name(), self.name()
            self.put(n, f"int {name}(int {argument}, int {option} = {self.expression('int', scope | {argument: 'int'}, 1)}) {{")
            inner = scope | {argument: "int", option: "int"}
            self.block(inner, n + 1, depth - 1, False, 2)
            self.put(n + 1, f"keep(int() {{ {option} += 1; return {option}? ? {option} : {argument}; }});")
            self.put(n + 1, f"return {self.expression('int', inner, 1)};")
            self.put(n, "}")
            self.put(n, f'println("<{name}({e("int", 1)})>,<{name}({e("int", 1)}, {option} = {e("int", 1)})>");')
            scope[name] = "function"
        elif kind == "later":
            # The function uses a variable with a later declaration.
            name, variable = self.name(), self.name()
            self.put(n, f"int {name}(int {self.name()}) {{ {variable} += 1; return {variable}; }}")
            self.put(n, f"int {variable} = {e('int', 1)};")
            scope[name], scope[variable] = "function", "int"
        elif kind == "swap":
            a, b = self.target("int", scope), self.target("int", scope)
            if a and b and a != b:
                self.put(n, f"<{a}, {b}> = <{e('int', 1)}, {a}>;")
                self.limit("int", a, n)
        elif kind == "print":
            self.put(n, f'println("<{e(ty)}>");')
        elif kind == "assert":
            self.put(n, f'assert {e("bool")} : "stop";')
        elif kind == "return":
            self.put(n, f"if ({e('bool', 1)}) return {e(ty)};")
        elif kind == "throw":
            self.put(n, f"if ({e('bool', 1)}) throw {e(r.choice(['int', 'str']), 1)};")
        elif kind in ("fail", "break", "continue"):
            label = f" {r.choice(labels)}" if r.random() < 0.3 else ""
            test = kind != "fail" or label or r.random() < 0.3
            self.put(n, f"if ({e('bool', 1)}) {{ {kind}{label}; }}" if test else "fail;")
        elif kind == "append":
            label = f"{r.choice(labels)}: " if r.random() < 0.3 else ""
            value = e("int")
            self.put(n, f"append {label}({value});" if label else f"append {value};")
        elif kind in ("if", "for"):
            text, names = self.clauses(scope)
            result = self.name() if kind == "for" and r.random() < 0.4 else None
            self.put(n, f"{result + ' = ' if result else ''}{self.label()}{kind} ({text}) {{")
            self.block(scope | names, n + 1, depth - 1, loop or kind == "for")
            self.labels.pop()
            if kind == "if" and r.random() < 0.6:
                self.put(n, "} else {")
                self.block(scope, n + 1, depth - 1, loop)
            self.put(n, "};" if result else "}")
            if result:
                self.put(n, f'println("<{result}>");')
        elif kind in ("while", "do"):
            count = self.name()
            self.put(n, f"int {count} = 0;")
            if kind == "while":
                self.put(n, f"{self.label()}while ({count} < {r.randint(1, 4)}, {self.condition(scope)[0]}) {{")
            else:
                self.put(n, f"{self.label()}do {{")
            self.put(n + 1, f"{count} += 1;")
            self.block(scope, n + 1, depth - 1, True)
            self.labels.pop()
            self.put(n, "}" if kind == "while" else f"}} while ({count} < {r.randint(1, 3)});")
        elif kind == "switch":
            self.put(n, f"switch ({e(r.choice(['int', 'T', 'list[int]']))}) {{")
            for _ in range(r.randint(1, 3)):
                name = self.name("int")
                text, names = r.choice([(f"int {name}", {name: "int"}), (f"leaf(int {name})", {name: "int"}), ("2", {}),
                                        (f"[int {name}, *_]", {name: "int"}), (f"pair(T {name}, _)", {name: "T"})])
                self.put(n + 1, f"case {text}: {{")
                self.block(scope | names, n + 2, depth - 1, loop, 2)
                self.put(n + 1, "}")
            self.put(n + 1, f"default: println({e('int', 1)});")
            self.put(n, "}")
        elif kind == "try":
            self.put(n, "try {")
            self.block(scope, n + 1, depth - 1, loop)
            name = self.name()
            self.put(n, f"}} catch int {name}: {{")
            self.block(scope | {name: "int"}, n + 1, depth - 1, loop, 2)
            if r.random() < 0.7:
                self.put(n, "} catch: {")
                self.block(scope, n + 1, depth - 1, loop, 2)
            if r.random() < 0.4:
                self.put(n, "} finally {")
                self.block(scope, n + 1, 0, False, 2)
            self.put(n, "}")
        elif kind == "visit":
            name = self.name("int")
            self.put(n, f"visit ({e('T')}) {{ case leaf(int {name}): {{")
            self.block(scope | {name: "int"}, n + 1, depth - 1, loop, 2)
            if r.random() < 0.3:
                self.put(n + 1, f"insert {e('T', 1)};")
            self.put(n, "} }")


def main():
    directory, seed = Path(sys.argv[1]), int(sys.argv[2])
    directory.mkdir(parents=True, exist_ok=True)
    for at in range(int(sys.argv[3]) if len(sys.argv) > 3 else 8):
        name, r = f"Random{seed}x{at}", random.Random(f"{seed}/{at}")
        text, calls = HEADER.format(name=name), ""
        for f in range(40):
            function = Function(r)
            scope = {"p": "int", "q": "list[int]", "u": "T"}
            for _ in range(r.randint(3, 6)):
                function.statement(scope, 1, 2, False)
            result = function.expression(r.choice(TYPES), scope, 2)
            body = "\n".join(function.lines)
            text += f'value f{f}(int p, list[int] q, T u) {{\n{body}\n  return {result};\n}}\ndefault value f{f}(int p, list[int] q, T u) = "failed";\n'
            for arguments in ("0, [], leaf(0)", "2, [3,1,2], t0", "5, [4,4], pair(leaf(5), leaf(6))"):
                calls += f"// > f{f}({arguments});\n// > flush();\n"
        (directory / f"{name}.rsc").write_text(text + calls)


if __name__ == "__main__":
    main()
