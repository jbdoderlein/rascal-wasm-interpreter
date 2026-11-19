module spacetime::demo::kata::PlainApp

// Kata without Spacetime: App.rsc with plain values instead of holes. The field types
// stay Kata types; the widgets and the parsing of the inputs are written here (with
// holes they come from Hole.rsc and SalixHole.rsc). The baseline "DSL without
// Spacetime" of RQ3 (eval/Sloc.rsc).

import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::kata::Kata;
import ParseTree;
import String;
import Map;
import Set;
import Type;
import util::UUID;
import util::Maybe;


// DSL Definition

data ObjRef = objref(loc id, str class);

data Obj = obj(loc id, str class, map[str, value] fields);

alias Model = tuple[
    map[loc, Obj] heap,
    Maybe[str] currentClass,
    map[str,map[str, str]] schema, // labels of the fields, for display
    map[str,map[str, Type]] types, // types of the fields, for the widgets and the inputs
    rel[str, str] computed // <class, field> of computed fields
];

alias MyLang = start[Kata];

data Msg
    = changeCurrentClass(str class)
    | deleteObject(loc ref)
    | newObject(loc uuid, str cl)
    | inputField(loc ref, str field, str input) // typed by the user
    | editField(loc ref, str field, value val)  // chosen by the user
    ;

set[str] accepted(Id c, MyLang k) = {"<c>"} + {"<s>" | Id s <- subClasses(c, k)};

value defaultValue((Type)`int`) = 0;
value defaultValue((Type)`bool`) = false;
value defaultValue((Type)`str`) = "";
value defaultValue((Type)`<Id _>`) = nothing();
value defaultValue((Type)`<Id _>*`) = {};

@synopsis{The value of an input (unchanged if it is not valid).}
value parseInput((Type)`int`, str s, value old, Model _) = /^-?[0-9]+$/ := s ? toInt(s) : old;
value parseInput((Type)`str`, str s, value _, Model _) = s;
value parseInput((Type)`<Id _>`, str s, value _, Model m) {
    for (loc l <- m.heap, "<l>" == s) {
        return just(objref(l, m.heap[l].class));
    }
    return nothing();
}

type[value] carrier((Type)`int`) = #int;
type[value] carrier((Type)`bool`) = #bool;
type[value] carrier((Type)`str`) = #str;

// Field Computation

int eval(type[int] _, (Expr)`<Int x>`, Model _, MyLang _, Obj _) = toInt("<x>");
str eval(type[str] _, (Expr)`<Str x>`, Model _, MyLang _, Obj _) = "<x>";
bool eval(type[bool] _, (Expr)`<Bool x>`, Model _, MyLang _, Obj _) = "<x>"=="true";
&T eval(type[&T] typt, (Expr)`(<Expr x>)`, Model m, MyLang k, Obj ob) = eval(typt, x, m, k, ob);

int eval(type[int] typt, (Expr)`<Expr lhs>+<Expr rhs>`, Model m, MyLang k, Obj ob) = eval(typt, lhs, m, k, ob)+eval(typt, rhs, m, k, ob);
int eval(type[int] typt, (Expr)`<Expr lhs>-<Expr rhs>`, Model m, MyLang k, Obj ob) = eval(typt, lhs, m, k, ob)-eval(typt, rhs, m, k, ob);
int eval(type[int] typt, (Expr)`<Expr lhs>*<Expr rhs>`, Model m, MyLang k, Obj ob) = eval(typt, lhs, m, k, ob)*eval(typt, rhs, m, k, ob);
int eval(type[int] typt, (Expr)`<Expr lhs>/<Expr rhs>`, Model m, MyLang k, Obj ob) = eval(typt, lhs, m, k, ob)/eval(typt, rhs, m, k, ob);

bool eval(type[bool] typt, (Expr)`<Expr lhs>&&<Expr rhs>`, Model m, MyLang k, Obj ob) = eval(typt, lhs, m, k, ob)&&eval(typt, rhs, m, k, ob);
bool eval(type[bool] typt, (Expr)`<Expr lhs>||<Expr rhs>`, Model m, MyLang k, Obj ob) = eval(typt, lhs, m, k, ob)||eval(typt, rhs, m, k, ob);

&T eval(type[&T] typt, (Expr)`<Id var>`, Model m, MyLang k, Obj ob) = typeCast(typt, ob.fields["<var>"]);


default &T eval(type[&T] typt, Expr x, Model m, MyLang k, Obj ob){
    throw "Eval not supported for now";
}

Obj evalObj(Model m, MyLang k, Obj x){
    for(Field f <- collectFields(parse(#Id, x.class), k), f has expr){
        x.fields["<f.name>"] = eval(carrier(f.\type), f.expr, m, k, x);
    }
    return x;
}

Model evalComputedField(Model m, MyLang k){
    m.heap = (id: evalObj(m, k, m.heap[id]) | id <- m.heap);
    return m;
}


// "Salix"-element definition

Model init(MyLang k){
    map[str,map[str, str]] schema = ("<c.name>" : ("<f.name>":"<f.label>"[1..-1] | f <- collectFields(c.name, k)) | /Class c := k);
    map[str,map[str, Type]] types = ("<c.name>" : ("<f.name>": f.\type | f <- collectFields(c.name, k), f has \type) | /Class c := k);
    rel[str, str] computed = {<"<c.name>", "<f.name>"> | /Class c := k, Field f <- collectFields(c.name, k), f has expr};
    return <
        (),
        isEmpty(schema) ? nothing() : just(getFirstFrom(domain(schema))),
        schema,
        types,
        computed
    >;
}

Obj emptyObject(MyLang k, str className, loc uuid){
    list[Field] lf = collectFields(parse(#Id, className), k);
    return obj(uuid, className, ("<f.name>" : defaultValue(f.\type) | f <- lf, f has \type));
}


Model update(Msg msg, MyLang k, Model model){
    switch(msg){
        case changeCurrentClass(str c): model.currentClass = just(c);
        case newObject(loc uuid, str className):{
            Obj newObj = emptyObject(k, className, uuid);
            model.heap = model.heap + (newObj.id: newObj);
        }
        case inputField(loc ref, str field, str s):{
            Type t = model.types[model.heap[ref].class][field];
            model.heap[ref].fields[field] = parseInput(t, s, model.heap[ref].fields[field], model);
        }
        case editField(loc ref, str field, value v):{
            model.heap[ref].fields[field] = v;
        }
        case deleteObject(loc ref):{
            model.heap = model.heap - (ref:model.heap[ref]);
        }
    }
    return evalComputedField(model, k);
}

set[ObjRef] toggle(set[ObjRef] rs, ObjRef r) = r in rs ? rs - {r} : rs + {r};

map[ObjRef, str] objectOptions(Model m, set[str] acc)
    = (objref(l, ob.class) : ("name" in ob.fields ? "<ob.fields["name"]>" : "<l>")
      | loc l <- m.heap, Obj ob := m.heap[l], ob.class in acc);

@synopsis{The widget of a field, by its type.}
void field((Type)`int`, int v, loc ref, str f, Model _, MyLang _){
    input(\type("number"), \value("<v>"), onInput(partial(inputField, ref, f)));
}

void field((Type)`str`, str v, loc ref, str f, Model _, MyLang _){
    input(\type("text"), \value(v), onInput(partial(inputField, ref, f)));
}

void field((Type)`bool`, bool v, loc ref, str f, Model _, MyLang _){
    input(\type("checkbox"), property("checked", v ? "true" : ""), onClick(editField(ref, f, !v)));
}

void field((Type)`<Id c>`, Maybe[ObjRef] v, loc ref, str f, Model m, MyLang k){
    options = objectOptions(m, accepted(c, k));
    select(onChange(partial(inputField, ref, f)), (){
        option(\value(""), property("selected", v == nothing() ? "true" : ""), "None");
        for (ObjRef r <- options) {
            option(\value("<r.id>"), property("selected", v == just(r) ? "true" : ""), options[r]);
        }
    });
}

void field((Type)`<Id c>*`, set[ObjRef] v, loc ref, str f, Model m, MyLang k){
    options = objectOptions(m, accepted(c, k));
    div((){
        for (ObjRef r <- options) {
            label((){
                input(\type("checkbox"), property("checked", r in v ? "true" : ""),
                    onClick(editField(ref, f, toggle(v, r))));
                text(options[r]);
            });
        }
    });
}

void view(MyLang k, Model m){
    div(style(("display": "flex")),(){
        div(style(("width": "30%")),(){
            ul((){
                for(str c <- m.schema){
                    li(onClick(changeCurrentClass(c)), () {
                        a(href("#"), classList(<"selected", just(c) == m.currentClass>), c);
                    });
                }
            });
        });
        div(style(("width": "70%")),(){
            if (just(str currentClass) := m.currentClass){
                table(style(("border": "solid 1px", "border-collapse": "collapse")),(){
                    thead((){
                        tr((){
                            for(str column <- m.schema[currentClass]){
                                th("<m.schema[currentClass][column]>");
                            }
                            th((){
                                button(onClick(newObject(uuid(), currentClass)),"Add");
                            });
                        });
                    });
                    tbody((){
                        for(loc refid <- m.heap, m.heap[refid].class == currentClass){
                            tr((){
                                for(str c <- m.schema[currentClass]){
                                    td((){
                                        if (<currentClass, c> in m.computed) {
                                            p("<m.heap[refid].fields[c]>");
                                        } else {
                                            field(m.types[currentClass][c], m.heap[refid].fields[c], refid, c, m, k);
                                        }
                                    });
                                }
                                td((){
                                    button(onClick(deleteObject(refid)),"Remove");
                                });
                            });
                        }
                    });
                });
            }
        });
    });
    return;
}

public DSLContract[Model,MyLang] plainContract = dslcontract(
  #MyLang,
  #Model,
  init,
  update,
  view
);

MyLang example() = parse(#MyLang, demos + "kata/person.kata");

str kataCss = "/spacetime/demo/kata/kata.css";

App[Model] KataPlain() = webApp(plainApp("Kata", example(), plainContract, css = [kataCss]), staticRoot);
