module spacetime::demo::kata::App

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

// This is a bit sad but no choice if you want to ovverride default
extend spacetime::lib::holes::Hole;
extend spacetime::lib::holes::SalixHole;


import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::kata::Kata;
import ParseTree;
import String;
import Map;
import Set;
import util::UUID;
import util::Maybe;


// New Type section

// This is very clever to put restriction into VType parameter
data VType = vNullableBoundedStrRef(set[str] cs) | vClassRef(set[str] accepted) | vClassMulti(set[str] accepted);

// Nullable
type[value] reify(vNullableBoundedStrRef(set[str] _)) = #Maybe[str];
value defaultValue(vNullableBoundedStrRef(set[str] cs)){
    if(isEmpty(cs)){
        return nothing();
    } else {
        return just(getFirstFrom(cs));
    }
}
// Runtime CHeck of type
bool valid(vNullableBoundedStrRef(set[str] cs), just(str c)) = c in cs;
bool valid(vNullableBoundedStrRef(set[str] cs), nothing()) = true;
Hole holeClassRef(map[str, map[str,str]] schema) = newHole(vNullableBoundedStrRef(domain(schema)));


data ObjRef = objref(loc id, str class);

set[str] accepted(Id c, MyLang k) = {"<c>"} + {"<s>" | Id s <- subClasses(c, k)};

Maybe[ObjRef] keepRef(set[str] acc, just(ObjRef r)) = r.class in acc ? just(r) : nothing();
Maybe[ObjRef] keepRef(set[str] _, nothing()) = nothing();
set[ObjRef] keepRefs(set[str] acc, set[ObjRef] rs) = {r | ObjRef r <- rs, r.class in acc};

set[ObjRef] toggle(set[ObjRef] rs, ObjRef r) = r in rs ? rs - {r} : rs + {r};

map[ObjRef, str] objectOptions(Model m, set[str] acc)
    = (objref(l, ob.class) : ("name" in ob.fields ? printInput(ob.fields["name"]) : "<l>")
      | loc l <- m.heap, Obj ob := m.heap[l], ob.class in acc);

// vClassRef
type[value] reify(vClassRef(set[str] _)) = #Maybe[ObjRef];

value defaultValue(vClassRef(set[str] _)) = nothing();

bool valid(vClassRef(set[str] acc), just(objref(_, str c))) = c in acc;


void fieldHole(h:hole(vClassRef(set[str] acc), Maybe[ObjRef] v), Msg(Hole) onHole, Model m){
    options = objectOptions(m, acc);
    select(onChange(partial(holeInput, onHole, h)), (){
        option(\value("nothing()"),
            property("selected", v == nothing() ? "true" : ""),
            "None");
        for (ObjRef r <- options) {
            option(\value("just(<r>)"),
                property("selected", v == just(r) ? "true" : ""),
                options[r]);
        }
    });
}

// vClassMulti
type[value] reify(vClassMulti(set[str] _)) = #set[ObjRef];

value defaultValue(vClassMulti(set[str] _)) = {};

bool valid(vClassMulti(set[str] acc), set[ObjRef] rs) = {r.class | ObjRef r <- rs} <= acc;


void fieldHole(h:hole(vClassMulti(set[str] acc), set[ObjRef] v), Msg(Hole) onHole, Model m){
    options = objectOptions(m, acc);
    div((){
        for (ObjRef r <- options) {
            label((){
                input(\type("checkbox"), property("checked", r in v ? "true" : ""),
                    onClick(onHole(put(h, toggle(v, r)))));
                text(options[r]);
            });
        }
    });
}


// Holes that need no model
default void fieldHole(Hole h, Msg(Hole) onHole, Model _){
    fieldHole(h, onHole);
}

// Type conversion

Hole holeFromType((Type)`int`, MyLang _) = newHole(vint());
Hole holeFromType((Type)`bool`, MyLang _) = newHole(vbool());
Hole holeFromType((Type)`str`, MyLang _) = newHole(vstr());
Hole holeFromType((Type)`<Id ref>`, MyLang k) = newHole(vClassRef(accepted(ref, k)));
Hole holeFromType((Type)`<Id multi>*`, MyLang k) = newHole(vClassMulti(accepted(multi, k)));





// DSL Definition

data Obj = obj(loc id, str class, Record fields);

alias Model = tuple[
    map[loc, Obj] heap,
    Hole currentClass, // we now this will always be a vsclassref
    map[str,map[str, str]] schema, // This is necessary for display
    rel[str, str] computed // <class, field> of computed fields, derived from code like schema
];

alias MyLang = start[Kata];

data Msg 
    = changeCurrentClass(Hole class) 
    | deleteObject(loc ref)
    | newObject(loc uuid, str cl)
    | editField(loc ref, str field, Hole val)
    ;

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

&T eval(type[&T] typt, (Expr)`<Id var>`, Model m, MyLang k, Obj ob) = get(typt,ob.fields["<var>"]);


default &T eval(type[&T] typt, Expr x, Model m, MyLang k, Obj ob){
    throw "Eval not supported for now";
}

Obj evalObj(Model m, MyLang k, Obj x){
    Id c = parse(#Id,x.class);
    RecordSchema recordSchema = schemaOf(x.fields);
    for(Field f <- collectFields(c,k), f has expr){
        x.fields["<f.name>"] = put(x.fields["<f.name>"],eval(
            reify(recordSchema["<f.name>"]), // THis is to bind type of return
            f.expr,
            m,
            k,
            x
        ));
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
    rel[str, str] computed = {<"<c.name>", "<f.name>"> | /Class c := k, Field f <- collectFields(c.name, k), f has expr};
    return <
        (),
        holeClassRef(schema),
        schema,
        computed
    >;
}

Obj emptyObject(MyLang k, str className, loc uuid){
    Id c = parse(#Id,className);
    list[Field] lf = collectFields(c, k);
    map[str, Hole] fieldsValue = (
        "<f.name>" : holeFromType(f.\type, k) | f <- lf, f has \type
    );
    return obj(
        uuid,
        className,
        fieldsValue
    );
}


Model update(Msg msg, MyLang k, Model model){
    switch(msg){
        case changeCurrentClass(Hole h): model.currentClass = put(model.currentClass, h.val);
        case newObject(loc uuid, str className):{
            Obj newObj = emptyObject(k, className, uuid);
            model.heap = model.heap + (newObj.id: newObj);
        }
        case editField(loc ref, str field, Hole h):{
            model.heap[ref].fields[field] = put(model.heap[ref].fields[field], h.val);
        }
        case deleteObject(loc ref):{
            model.heap = model.heap - (ref:model.heap[ref]);
        }
    }
    return evalComputedField(model, k);
}

void view(MyLang _, Model m){
    div(style(("display": "flex")),(){
        div(style(("width": "30%")),(){
            ul((){
                for(str c <- m.schema){
                    li(onClick(changeCurrentClass(put(m.currentClass, just(c)))), () {
                        a(href("#"), classList(<"selected", just(c) == get(#Maybe[str],m.currentClass)>), c);
                    });
                }
            });
        });
        div(style(("width": "70%")),(){
            if (just(str currentClass) := get(#Maybe[str],m.currentClass)){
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
                                            displayHole(m.heap[refid].fields[c]);
                                        } else {
                                            Msg(Hole) fieldUpdate = partial(editField, refid, c);
                                            fieldHole(m.heap[refid].fields[c], fieldUpdate, m);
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

App[Model] KataSimple() = webApp(plainApp("Kata", example(), plainContract, css = [kataCss]), staticRoot);

