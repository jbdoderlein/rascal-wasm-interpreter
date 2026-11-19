#!/usr/bin/env python3
"""Inventory pinned Rascal source. This script does not test runtime portability."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
REFERENCE = ROOT / "references/rascal"
REVISION = "92135ec11c531a9d92697ba4ea158f16a496d119"
LIBRARY = "src/org/rascalmpl/library/"
OUTPUT = Path(__file__).with_name("modules.json")
IDENTIFIER = r"(?:\\[A-Za-z_][\w-]*|[A-Za-z_][\w]*)"
NAME = IDENTIFIER + r"(?:::" + IDENTIFIER + r")*"
HEADER = re.compile(r"(?m)^[ \t]*(module|import|extend)\s+(" + NAME + r")")
JAVA = re.compile(r"(?m)^[ \t]*(?:(?:public|private|default|test|static)\s+)*java\s+")
SYNTAX = re.compile(r"(?m)^[ \t]*(?:(?:public|private|start)\s+)*(syntax|lexical|layout|keyword)\s+" + NAME)


def git(*args, data=None):
    return subprocess.run(["git", "-C", str(REFERENCE), *args], input=data,
                          stdout=subprocess.PIPE, check=True).stdout


def pinned_sources():
    """Read Git objects. Do not include worktree edits or untracked files."""
    entries = []
    for entry in git("ls-tree", "-rz", REVISION, "--", LIBRARY).split(b"\0"):
        if not entry:
            continue
        metadata, path = entry.split(b"\t", 1)
        if path.endswith(b".rsc"):
            entries.append((path.decode()[len(LIBRARY):], metadata.split()[2].decode()))
    entries.sort()
    payload = git("cat-file", "--batch", data="".join(blob + "\n" for _, blob in entries).encode())
    offset = 0
    for path, blob in entries:
        end = payload.index(b"\n", offset)
        header = payload[offset:end].split()
        assert header[:2] == [blob.encode(), b"blob"]
        size = int(header[2])
        content = payload[end + 1:end + 1 + size]
        offset = end + size + 2
        yield path, blob, content
    assert offset == len(payload)


def mask_source(source):
    """Mask comments, tags, and literals. Preserve offsets and line numbers.

    Tag bodies use balanced braces. A backslash escapes the next character.
    Tag text is not code. Quotes inside a tag do not change tag boundaries.
    This scanner is not a Rascal parser. Declaration patterns remain bounded.
    """
    masked = list(source)
    annotations = []
    i = 0

    def erase(start, end):
        masked[start:end] = ["\n" if c == "\n" else " " for c in source[start:end]]

    while i < len(source):
        start = i
        if source.startswith("//", i):
            i = source.find("\n", i)
            if i < 0:
                i = len(source)
        elif source.startswith("/*", i):
            end = source.find("*/", i + 2)
            if end < 0:
                raise ValueError("A block comment has no end.")
            i = end + 2
        elif source[i] == "@" and (tag := re.match(r"@([A-Za-z_][\w]*)\s*\{", source[i:])):
            body = i + tag.end()
            i = body
            depth = 1
            while i < len(source) and depth:
                if source[i] == "\\":
                    i += 2
                    continue
                depth += (source[i] == "{") - (source[i] == "}")
                i += 1
            if depth:
                raise ValueError(f"The tag at offset {start} has no end.")
            if tag[1] == "javaClass":
                annotations.append({"line": source.count("\n", 0, start) + 1,
                                    "class": source[body:i - 1].strip(),
                                    "text": source[start:i]})
        elif source[i] in ('"', '`', '|'):
            delimiter = source[i]
            # A vertical bar also separates grammar and ADT alternatives.
            # A location literal starts with a URI scheme, including an empty path.
            if delimiter == '|' and not re.match(r"\|[A-Za-z][A-Za-z0-9+.-]*:", source[i:]):
                i += 1
                continue
            i += 1
            while i < len(source):
                if source[i] == "\\":
                    i += 2
                elif source[i] == delimiter:
                    i += 1
                    break
                else:
                    i += 1
        elif source[i] == "\\":
            # Escaped grammar characters must not start comments or literals.
            i += 2
            continue
        else:
            i += 1
            continue
        erase(start, min(i, len(source)))
    return "".join(masked), annotations


def java_end(code, start):
    """Find the declaration end. Ignore semicolons in callback defaults."""
    depth = 0
    for i in range(start, len(code)):
        if code[i] in "([{":
            depth += 1
        elif code[i] in ")]}":
            depth -= 1
        elif code[i] == ";" and depth == 0:
            return i + 1
    raise ValueError("A Java declaration has no end.")


def evidence(source, match, end=None):
    end = match.end() if end is None else end
    return {"line": source.count("\n", 0, match.start()) + 1,
            "end_line": source.count("\n", 0, end) + 1,
            "text": source[match.start():end].strip()}


def family(name):
    parts = name.split("::")
    if len(parts) == 1:
        return "core"
    return "::".join(parts[:2]) if parts[0] in {"lang", "analysis", "resource"} else parts[0]


# These labels identify service boundaries. They do not exclude portable APIs.
HOST_MODULES = {
    "Content": "content presentation, file responses, and request callbacks",
    "DateTime": "clock, timezone, and locale services mixed with value operations",
    "IO": "URI resolvers, files, console, and process environment",
    "Location": "file identity and Maven lookup mixed with URI value operations",
    "ValueIO": "file serialization mixed with in-memory value serialization",
    "analysis::diff::edits::FileSystemChanges": "filesystem changes",
    "analysis::formalconcepts::CXTIO": "file input and output",
    "lang::java::Compiler": "Java compilation",
    "lang::java::Runner": "Java execution",
    "lang::smtlib2::solve::Z3": "external solver process",
    "resource::jdbc::JDBC": "database connections",
    "util::Benchmark": "clock, memory, and runtime measurements",
    "util::Clipboard": "system clipboard",
    "util::Eval": "interpreter evaluation service",
    "util::FileSystem": "filesystem traversal",
    "util::IDEServices": "IDE interaction",
    "util::Monitor": "runtime monitoring",
    "util::PathConfig": "project paths and package environment",
    "util::Progress": "progress reporting",
    "util::REPL": "terminal and interpreter session",
    "util::Reflective": "interpreter and module reflection",
    "util::ShellExec": "system processes",
    "util::SystemAPI": "runtime and system services",
    "util::Test": "interpreter test execution",
    "lang::paths::Windows": "system-dependent path interpretation",
    "util::Webserver": "HTTP server",
}


def host_reason(name):
    if name in HOST_MODULES:
        return HOST_MODULES[name]
    if name.startswith("vis::"):
        return "visualization and content presentation"
    if name.startswith("lang::") and name.endswith("::IO"):
        return "format conversion mixed with URI input and output"
    if name.startswith("lang::rascal::grammar::storage::"):
        return "stored parser and filesystem services"
    return None


def language_family(name):
    return (name in {"Grammar", "Type", "ParseTree"}
            or name.startswith(("analysis::grammars::", "lang::rascal::", "lang::sdf2::")))


def extract(path, blob, content):
    source = content.decode("utf-8")
    code, annotations = mask_source(source)
    headers = list(HEADER.finditer(code))
    modules = [m for m in headers if m[1] == "module"]
    if len(modules) != 1:
        raise ValueError(f"{path}: expected one module declaration, got {len(modules)}")
    name = modules[0][2]
    canonical = name.replace("\\", "")
    deps = []
    for match in headers:
        if match[1] == "module":
            continue
        # Require a semicolon after the module name. Keep original source text.
        end = re.match(r"\s*;", code[match.end():])
        if not end:
            raise ValueError(f"{path}: dependency has no semicolon")
        stop = match.end() + end.end()
        deps.append({"kind": match[1], "module": match[2],
                     "canonical_module": match[2].replace("\\", ""),
                     "line": source.count("\n", 0, match.start()) + 1,
                     "text": source[match.start():stop].strip()})
    java = [evidence(source, m, java_end(code, m.end())) for m in JAVA.finditer(code)]
    syntax = [evidence(source, m) for m in SYNTAX.finditer(code)]
    parts = path.split("/")
    role = "tests_examples" if ("tests" in parts or "examples" in parts
             or re.search(r"(?:Tests|Demo)\.rsc$", path)) else "library"
    # Remove grammar declarations. Semicolons in character classes do not end them.
    residual = list(code)
    for match in SYNTAX.finditer(code):
        i = match.end()
        brackets = 0
        while i < len(code):
            if code[i] == "\\":
                i += 2
                continue
            if code[i] == "[":
                brackets += 1
            elif code[i] == "]":
                brackets -= 1
            elif code[i] == ";" and brackets == 0:
                i += 1
                break
            i += 1
        residual[match.start():i] = " " * (i - match.start())
    residual = "".join(residual)
    residual = HEADER.sub("", residual)
    residual = re.sub(r"[\s;]", "", residual)
    syntax_only = bool(syntax) and not residual and not java and not annotations
    return {"path": "rascal/" + LIBRARY + path, "relative_path": path,
            "module": name, "canonical_module": canonical, "module_line": source.count("\n", 0, modules[0].start()) + 1,
            "path_module_matches": name.replace("\\", "") == path[:-4].replace("/", "::"),
            "git_blob": blob, "sha256": hashlib.sha256(content).hexdigest(),
            "dependencies": deps, "has_java_binding": bool(java or annotations),
            "java_declarations": java, "java_classes": annotations,
            "source_kind": "java_binding_present" if java or annotations else "source_only",
            "syntax_declarations": syntax, "syntax_only_candidate": syntax_only, "role": role, "family": family(name),
            "host_service_boundary": host_reason(canonical),
            "language_prerequisite_family": language_family(canonical) or bool(syntax)}


def scanner_checks():
    source = '''@synopsis{Example { nested }\nimport Fake;\njava bool fake();\n}
// import Comment;
/* java bool comment(); */
module Probe
import Real;
extend Base;
str s = "java bool string();\\nimport StringExample;";
str t = `import ConcreteExample;`;
@javaClass{example.Primitive}
public java bool real();
'''
    code, tags = mask_source(source)
    assert [(m[1], m[2]) for m in HEADER.finditer(code)] == [
        ("module", "Probe"), ("import", "Real"), ("extend", "Base")]
    assert len(list(JAVA.finditer(code))) == 1
    assert [tag["class"] for tag in tags] == ["example.Primitive"]


def build():
    scanner_checks()
    rows = [extract(*entry) for entry in pinned_sources()]
    assert len(rows) == 479, len(rows)
    by_name = {row["canonical_module"]: row for row in rows}
    assert len(by_name) == len(rows), "Duplicate module names need review."
    for row in rows:
        visited = set()
        pending = [d["canonical_module"] for d in row["dependencies"]]
        missing = set()
        while pending:
            name = pending.pop()
            if name in visited:
                continue
            visited.add(name)
            if name not in by_name:
                missing.add(name)
                continue
            pending.extend(d["canonical_module"] for d in by_name[name]["dependencies"])
        row["reachable_host_service_modules"] = sorted(
            name for name in visited if name in by_name and by_name[name]["host_service_boundary"])
        row["unresolved_dependency_modules"] = sorted(missing)
        row["reachable_java_binding_count"] = sum(
            name in by_name and by_name[name]["has_java_binding"] for name in visited)
        row["dependency_candidate"] = (
            "host_service_review" if row["host_service_boundary"] or row["reachable_host_service_modules"]
            else "primitive_review" if row["has_java_binding"] or row["reachable_java_binding_count"]
            else "source_closure_review")
        labels = []
        if row["role"] == "tests_examples":
            labels.append("tests_examples")
        if row["syntax_declarations"] and not row["has_java_binding"]:
            labels.append("syntax_declarations_present")
        if row["syntax_only_candidate"]:
            labels.append("syntax_only_candidate")
        if (row["source_kind"] == "source_only" and row["role"] == "library"
                and not row["syntax_only_candidate"]):
            labels.append("pure_rascal_helper_candidate")
        if row["has_java_binding"]:
            labels.append("rust_primitive_review_candidate")
            if not row["host_service_boundary"] and row["canonical_module"] != "lang::rascal::matching::Fingerprint":
                labels.append("portable_java_primitive_candidate")
        if row["host_service_boundary"]:
            labels.append("host_service_bound_family")
        if row["language_prerequisite_family"]:
            labels.append("language_prerequisite_family")
        row["candidate_labels"] = labels
        row["runtime_portability"] = "not_tested"
    assert all(row["path_module_matches"] for row in rows)
    assert not any(row["unresolved_dependency_modules"] for row in rows)
    assert [d["module"] for d in by_name["Boolean"]["dependencies"]] == ["Exception"]
    assert by_name["Type"]["dependencies"] == []
    assert [(d["kind"], d["module"]) for d in by_name["ParseTree"]["dependencies"]] == [
        ("extend", "List"), ("extend", "Message"), ("extend", "Type"),
        ("import", "Node"), ("import", "Set")]
    assert all(re.search(r"\)\s*(?:throws[\w,\s]*)?;$", d["text"])
               for r in rows for d in r["java_declarations"])
    assert any('throw ""; },' in d["text"]
               for d in by_name["lang::json::IO"]["java_declarations"])
    assert not by_name["Content"]["has_java_binding"]
    assert by_name["Content"]["host_service_boundary"]
    assert by_name["lang::smtlib2::solve::Z3"]["host_service_boundary"]
    summary = {
        "modules": len(rows),
        "source_kinds": dict(sorted(Counter(r["source_kind"] for r in rows).items())),
        "roles": dict(sorted(Counter(r["role"] for r in rows).items())),
        "dependency_candidates": dict(sorted(Counter(r["dependency_candidate"] for r in rows).items())),
        "families": dict(sorted(Counter(r["family"] for r in rows).items())),
        "candidate_labels": dict(sorted(Counter(label for r in rows for label in r["candidate_labels"]).items())),
        "import_declarations": sum(d["kind"] == "import" for r in rows for d in r["dependencies"]),
        "extend_declarations": sum(d["kind"] == "extend" for r in rows for d in r["dependencies"]),
        "java_declarations": sum(len(r["java_declarations"]) for r in rows),
        "java_class_annotations": sum(len(r["java_classes"]) for r in rows),
        "library_candidate_labels": dict(sorted(Counter(label for r in rows if r["role"] == "library" for label in r["candidate_labels"]).items())),
        "library_dependency_candidates": dict(sorted(Counter(r["dependency_candidate"] for r in rows if r["role"] == "library").items())),
        "library_source_kinds": dict(sorted(Counter(r["source_kind"] for r in rows if r["role"] == "library").items())),
        "modules_reaching_host_services": sum(bool(r["reachable_host_service_modules"]) for r in rows),
        "syntax_only_library_candidates": sum(r["syntax_only_candidate"] and r["role"] == "library" for r in rows),
        "runtime_tested_modules": 0,
    }
    return {"schema_version": 1, "reference_revision": REVISION,
            "source_basis": "pinned Git blobs, not the working tree",
            "library_root": "rascal/" + LIBRARY.rstrip("/"),
            "classification_status": "Source metadata and review candidates. No architecture decision or runtime proof.",
            "summary": summary, "modules": rows}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Compare generated bytes. Do not write output.")
    args = parser.parse_args()
    result = build()
    generated = json.dumps(result, indent=2, ensure_ascii=False) + "\n"
    if args.check:
        if not OUTPUT.exists() or OUTPUT.read_bytes() != generated.encode():
            raise SystemExit("Inventory differs. Run inventory.py to generate modules.json.")
    else:
        OUTPUT.write_bytes(generated.encode())
    print(json.dumps(result["summary"], indent=2))
    print("Inventory matches." if args.check else "Inventory generated.")


if __name__ == "__main__":
    main()
