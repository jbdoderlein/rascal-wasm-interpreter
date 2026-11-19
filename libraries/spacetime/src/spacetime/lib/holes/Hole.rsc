module spacetime::lib::holes::Hole

import Type;
import ValueIO;
import String;
import util::Maybe;
import Exception;

import spacetime::core::Exception;

// Type language of runtime holes. Open ADT: languages extend it (like vref(str class)).
// This is not complete : the idea is to map to rascal type value so it's "complete"
data VType
  = vint()
  | vbool()
  | vstr()
  | vloc()
  | vlist(VType elem)
  | vset(VType elem)
  | vmaybe(VType elem)
  ;

// Invariant: typeOf(val) <: carrier(typ)
data Hole = hole(VType typ, value val);

// A code-bound record: named holes whose names and types come from the code
// This is an helper, I don t know if it should be transfered as a rascal named tuple
alias Record = map[str, Hole];
alias RecordSchema = map[str, VType];

// Hole errors. Declared here because they mention VType (STException is open).
data STException
  = InvalidInput(VType expected, str input)
  | IllegalHoleAccess(VType holeType, Symbol requested)
  | IllegalHoleStore(VType holeType, value stored)
  | NoDefaultValue(VType typ)
  ;


// Carrier: the rascal type actually storing a VType.
// reify must be implemented for every VType; it carries the ADT definitions needed by ValueIO.

type[value] reify(vint()) = #int;
type[value] reify(vbool()) = #bool;
type[value] reify(vstr()) = #str;
type[value] reify(vloc()) = #loc;
type[value] reify(vlist(VType t)) = type(\list(reify(t).symbol), reify(t).definitions);
type[value] reify(vset(VType t)) = type(\set(reify(t).symbol), reify(t).definitions);
type[value] reify(vmaybe(VType t))
    = type(\adt("Maybe", [reify(t).symbol]), #Maybe[value].definitions + reify(t).definitions);

Symbol carrier(VType t) = reify(t).symbol;


// Default values

value defaultValue(vint()) = 0;
value defaultValue(vbool()) = false;
value defaultValue(vstr()) = "";
value defaultValue(vloc()) = |unknown:///|;
value defaultValue(vlist(_)) = [];
value defaultValue(vset(_)) = {};
value defaultValue(vmaybe(_)) = nothing();

default value defaultValue(VType t) {
    throw NoDefaultValue(t);
}

// Every hole built here goes through checked: holes are valid by construction
// (as long as the hole constructor is not called directly).
Hole checked(Hole h) {
    if (!subtype(typeOf(h.val), carrier(h.typ)) || !valid(h.typ, h.val)) {
        throw IllegalHoleStore(h.typ, h.val);
    }
    return h;
}

Hole newHole(VType t) = checked(hole(t, defaultValue(t)));

// Checked access: the only place where interpreter code should cast

&T get(type[&T] t, Hole h) {
    if (!subtype(carrier(h.typ), t.symbol)) {
        throw IllegalHoleAccess(h.typ, t.symbol);
    }
    return typeCast(t, h.val);
}

// Refinement on top of the carrier type (e.g. value must be one of the classes of the code)
// not all(...): in rascal all over an empty collection is false
bool valid(vlist(VType t), list[value] xs) = !any(x <- xs, !valid(t, x));
bool valid(vset(VType t), set[value] xs) = !any(x <- xs, !valid(t, x));
bool valid(vmaybe(VType t), just(value v)) = valid(t, v);
default bool valid(VType _, value _) = true;

Hole put(Hole h, value v) = checked(hole(h.typ, v));


// Parsing user input (UI). Input is rascal value syntax, except str which is taken raw.

value parseInput(vstr(), str s) = s;

default value parseInput(VType t, str s) {
    try {
        return readTextValueString(reify(t), s);
    }
    catch ParseError(_): throw InvalidInput(t, s); // not valid value syntax
    catch IO(_): throw InvalidInput(t, s);         // valid syntax, wrong type
}

Hole updateFromString(Hole h, str s) = put(h, parseInput(h.typ, s));

// Inverse of parseInput: parseInput(h.typ, printInput(h)) == h.val
str printInput(hole(vstr(), str s)) = s;
default str printInput(Hole h) = "<h.val>";


// Migration between types. Languages specialise by adding overloads.

value migrate(VType a, VType b, value v) = v when a == b;

value migrate(vstr(), vint(), str s) = (/^[\-]?[0-9]+$/ := s) ? toInt(s) : 0;
value migrate(vbool(), vint(), bool b) = b ? 1 : 0;

value migrate(vstr(), vbool(), str s) = s == "true";
value migrate(vint(), vbool(), int i) = i != 0;

value migrate(VType _, vstr(), value v) = "<v>";

value migrate(vlist(VType a), vlist(VType b), list[value] xs) = [migrate(a, b, x) | x <- xs];
value migrate(VType a, vlist(VType b), value v) = [migrate(a, b, v)] when !(vlist(_) := a);

value migrate(vset(VType a), vset(VType b), set[value] xs) = {migrate(a, b, x) | x <- xs};
value migrate(VType a, vset(VType b), value v) = {migrate(a, b, v)} when !(vset(_) := a);

value migrate(vmaybe(VType a), vmaybe(VType b), just(value v)) = just(migrate(a, b, v));
value migrate(vmaybe(_), vmaybe(_), nothing()) = nothing();

// Fallback: every pair of types has a migration, possibly lossy
default value migrate(VType _, VType to, value _) = defaultValue(to);

Hole migrate(Hole h, VType to) = checked(hole(to, migrate(h.typ, to, h.val)));
Hole migrate(Hole h, Hole to) = migrate(h, to.typ);

// Records. Old types are read from the holes, so migration only needs the new schema.

RecordSchema schemaOf(Record r) = (f : r[f].typ | f <- r);

Maybe[Hole] onAddDefault(str _, VType t) = just(newHole(t));
Maybe[Hole] onRemoveDefault(str _, Hole _) = nothing();
Hole onChangeDefault(str _, Hole h, VType t) = migrate(h, t);

Record migrateRecord(Record r, RecordSchema newSchema,
        Maybe[Hole](str, VType) onAdd = onAddDefault,
        Maybe[Hole](str, Hole) onRemove = onRemoveDefault,
        Hole(str, Hole, VType) onChange = onChangeDefault) {
    Record res = ();
    for (str f <- newSchema) {
        if (f notin r) {
            if (just(Hole h) := onAdd(f, newSchema[f])) res[f] = h;
        } else {
            res[f] = r[f].typ == newSchema[f] ? r[f] : onChange(f, r[f], newSchema[f]);
        }
    }
    for (str f <- r, f notin newSchema, just(Hole h) := onRemove(f, r[f])) {
        res[f] = h;
    }
    return res;
}
