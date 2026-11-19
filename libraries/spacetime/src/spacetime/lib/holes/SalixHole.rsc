module spacetime::lib::holes::SalixHole

/*
Salix views for Hole. fieldHole takes a Msg(Hole): the browser string is parsed
server side (partial closures run in rascal) against the type of the displayed hole.
Languages add widgets for their own VType by overloading fieldHole.
*/

import spacetime::lib::holes::Hole;

import salix::HTML;
import salix::Core;


// Unparsable input (e.g. "-" while typing a number) leaves the hole unchanged
Msg holeInput(Msg(Hole) onHole, Hole h, str s) {
    try {
        return onHole(updateFromString(h, s));
    }
    catch InvalidInput(_, _): return onHole(h);
}

void displayHole(Hole h){
    p(printInput(h));
}

void fieldHole(h:hole(vstr(), str v), Msg(Hole) onHole){
    input(\type("text"), \value(v), onInput(partial(holeInput, onHole, h)));
}

void fieldHole(h:hole(vstr(), str v), Msg(str) onHole){
    input(\type("text"), \value(v), onInput(onHole));
}

void fieldHole(h:hole(vint(), int v), Msg(Hole) onHole){
    input(\type("number"), \value("<v>"), onInput(partial(holeInput, onHole, h)));
}

void fieldHole(h:hole(vint(), int v), Msg(str) onHole){
    input(\type("number"), \value("<v>"), onInput(onHole));
}

void fieldHole(h:hole(vbool(), bool v), Msg(Hole) onHole){
    input(\type("checkbox"), property("checked", v ? "true" : ""), onClick(onHole(put(h, !v))));
}

void fieldHole(h:hole(vbool(), bool v), Msg(str) onHole){
    input(\type("checkbox"), property("checked", v ? "true" : ""), onClick(onHole("<!v>")));
}

// Fallback: edit any value as rascal value syntax
default void fieldHole(Hole h, Msg(Hole) onHole){
    input(\type("text"), \value(printInput(h)), onChange(partial(holeInput, onHole, h)));
}

