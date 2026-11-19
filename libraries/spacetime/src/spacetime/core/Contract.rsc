module spacetime::core::Contract

import salix::HTML;
import salix::Core;
import ParseTree;
import util::Maybe;

import spacetime::core::Trace;

data NestedWord = open() | close() | plain();

// sourceEdit: from the code editor; codeEdit: from the DSL's own view, editing one region
data Msg = sourceEdit(str source, str region = "") | codeEdit(str part, str newSource);

data DSLContract[&RTS, &Code] = dslcontract(
  // MVU semantics of the DSL
  type[&Code] \syntax,
  // The model type, to read a state edit. Not type[&RTS]: the interpreter cannot reify
  // every model type (e.g. Maybe[Item] in small-step QL); with `#value`, state edits are refused.
  type[value] modelType,
  &RTS(&Code) init,
  &RTS(Msg, &Code, &RTS) update,
  void(&Code, &RTS) view,
  // SpaceTime contract
  bool(&Code, &RTS) safePoint = defaultSafePoint, // whether the code may be changed in this state
  void(&Code, &Code, &RTS, &RTS) compareView = makeDefaultCompare(view),
  NestedWord(Msg, &Code, &RTS) nesting = defaultNesting,
  &RTS(&Code, &Code, &RTS) migrateModel = defaultMigrateModel,
  list[Msg](&Code, &Code, &RTS, &RTS, Msg) migrateMsg = defaultMigrateMsg,
  rel[int,int](Trace[&RTS, Msg, &Code], Trace[&RTS, Msg, &Code], list[int], list[int], rel[int, int],map[Msg, Maybe[list[Msg]]]) align = defaultAlign,
  // Editing
  bool(&Code) typeCheck = defaultTypeCheck,
  &Code(str) parser = syntaxParser(\syntax),
  str(&Code) printer = defaultPrinter,
  // parse an edit of one region of the code (for editors showing it in several parts)
  &Code(&Code, str, str) parseRegion = wholeParser(parser),
  // editor(code, region key, readonly)
  void(&Code, str, bool) editor = textEditor(printer)
);

void(&Code, str, bool) textEditor(str(&Code) printer)
  = void(&Code code, str _, bool ro) { codeArea(printer(code), ro); };

void codeArea(str source, bool ro, Msg(str) onEdit = sourceEdit) {
  if(ro){
    textarea(class("st-code"), true, spellcheck(false), readonly(true), \value(source));
  } else {
    textarea(class("st-code"), true, spellcheck(false), \value(source), onInput(onEdit));
  }
}

// ParseTree's `parser`, not `parse`: its type parameter is not bounded by Tree, as &Code is not
&Code(str) syntaxParser(type[&Code] t){
  &Code(value, loc) p = parser(t);
  return &Code(str source) { return p(source, |unknown:///|); };
}

&Code(&Code, str, str) wholeParser(&Code(str) parser)
  = &Code(&Code _, str _, str source) { return parser(source); };

Msg regionEdit(str region, str source) = sourceEdit(source, region = region);

str defaultPrinter(&Code code) = "<code>";

Msg(str) codeEditOf(str region) = partial(Msg::codeEdit, region);

bool defaultTypeCheck(&Code _) = true;

bool defaultSafePoint(&Code _, &RTS _) = true;

NestedWord defaultNesting(Msg _, &Code _, &RTS _) = plain();

void(&Code,&Code,&RTS, &RTS) makeDefaultCompare(void(&Code,&RTS) view){
  return void(&Code oldC, &Code newC, &RTS old, &RTS new){
    view(oldC,old);
    view(newC,new);
  };
}

&RTS defaultMigrateModel(&Code _, &Code _, &RTS m) = m;

list[Msg] defaultMigrateMsg(&Code _, &Code _, &RTS _, &RTS _, Msg m) = [m];

rel[int,int] defaultAlign (Trace[&RTS, Msg, &Code] _, Trace[&RTS, Msg, &Code] _, list[int] _, list[int] _,rel[int, int] l,map[Msg, Maybe[list[Msg]]] _) = l;
