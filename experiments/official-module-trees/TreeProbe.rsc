module TreeProbe

import ParseTree;
import Node;
import List;
import lang::json::IO;
import lang::rascal::\syntax::Rascal;

Tree parseModule(str input, loc origin) = parse(#Module, input, origin);
Tree parseStart(str input, loc origin) = parse(#start[Module], input, origin);
bool inspectModule(Module m) = Module n := m && n is \default
    && n has header && n has body && "<n.header.name>" == "Tiny";

// Flat descriptors keep the test transport below the JSON nesting limit.
str canonical(value root) {
    list[value] pending = [root];
    list[value] records = [];
    list[int] enqueue(list[value] children) {
        int first = size(pending);
        pending += children;
        return [first..size(pending)];
    }
    int index = 0;
    while (index < size(pending)) {
        value current = pending[index];
        map[str,value] result = ();
        if (int n := current) result = ("integer": "<n>");
        else if (str s := current) result = ("string": s);
        else if (bool b := current) result = ("bool": b);
        else if (loc l := current) result = ("location": "<l>");
        else if (list[value] xs := current) result = ("list": enqueue(xs));
        else if (set[value] xs := current) result = ("set": enqueue([x | x <- xs]));
        else if (node n := current) {
            result = ("constructor": getName(n), "children": enqueue(getChildren(n)));
            if (Tree t := n) result["datatype"] = "Tree";
            else if (Symbol s := n) result["datatype"] = "Symbol";
            else if (Production p := n) result["datatype"] = "Production";
            else if (Attr a := n) result["datatype"] = "Attr";
            else if (Associativity a := n) result["datatype"] = "Associativity";
            else if (CharRange r := n) result["datatype"] = "CharRange";
            else if (Condition c := n) result["datatype"] = "Condition";
            map[str,value] keywords = getKeywordParameters(n);
            if (keywords != ()) {
                map[str,value] encoded = ();
                for (key <- keywords) {
                    encoded[key] = size(pending);
                    pending += [keywords[key]];
                }
                result["keywords"] = encoded;
            }
        } else throw "Unexpected public tree value";
        records += [result];
        index += 1;
    }
    return asJSON(records);
}

str renderModule(str input, loc origin) {
    Module actual = parse(#Module, input, origin);
    assert inspectModule(actual);
    assert "<actual>" == input;
    return canonical(actual);
}
str renderStart(str input, loc origin) {
    Tree actual = parseStart(input, origin);
    assert "<actual>" == input;
    return canonical(actual);
}
