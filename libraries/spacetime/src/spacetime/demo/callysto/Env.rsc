module spacetime::demo::callysto::Env

extend spacetime::demo::callysto::App;


// With spacetime: editing a cell sends a code edit to spacetime
void view(start[Notebook] notebook, Model model) {
    notebookView(notebook, model, true);
}

// Each cell next to its counterpart (same id): the earlier branch on the left, this state on the right
void compare(start[Notebook] oldCode, start[Notebook] newCode, Model before, Model after) {
    map[int, CellContent] oldCells = (toInt("<c.id>") : unpackCell(c) | Cell c <- oldCode.top.cells);
    map[int, CellContent] newCells = (toInt("<c.id>") : unpackCell(c) | Cell c <- newCode.top.cells);
    div(class("cy-notebook"), ( ){
        for (int id <- sort(toList(domain(oldCells) + domain(newCells)))) {
            div(class("cy-split"), ( ){
                compareSide(id, oldCells, before, false);
                compareSide(id, newCells, after, true);
                });
        }
        });
}

void compareSide(int id, map[int, CellContent] cells, Model model, bool editable) {
    if (id notin cells) {
        div(class("cy-cell cy-missing"));
        return;
    }
    CellContent c = cells[id];
    div(class("cy-cell cy-<c.cellType is python ? "python" : "markdown">"), ( ){
        div(class("cy-cell-head"), ( ){
            span(class("cy-prompt"), "[<id>]");
            });
        if (editable) {
            textarea(
                class("cy-source"), spellcheck(false), \value(c.text), onChange(codeEditOf("<id>"))
            );
        }
        else {
            pre(class("cy-source"), c.text);
        }
        if (id in model.outputs) {
            pre(class("cy-output"), model.outputs[id]);
        }
        });
}

Model migrateCallystoModel(
    start[Notebook] oldCode,
    start[Notebook] newCode,
    Model model) {
    // no kernel replay: the model keeps its kernelState, and the next runCell restores that snapshot
    model.cells = ();
    model = registerCells(newCode, model);
    for (i <- model.outputs) {
        if (i notin model.cells) {
            // Remove outputs for cells that don't exist anymore
            model.outputs = delete(model.outputs, i);
        }
    }
    return model;
}

list[Msg] migrateCallystoMsg(start[Notebook] _, start[Notebook] _, Model _, Model _, msg: runAll()) {
    return [msg];
}

// Correct ???
list[Msg] migrateCallystoMsg(start[Notebook] _, start[Notebook] _, Model _, Model _, msg: finishRun()) {
    return [msg];
}

list[Msg] migrateCallystoMsg(
    start[Notebook] _, start[Notebook] _, Model _, Model newModel, msg: runUntilCell(int id)) {
    list[Msg] result = [msg];
    if (id notin newModel.cells) {
        int newId = findNextSmallestId(newModel.cells, id);
        if (newId == 0) {
            result = [];
        }
        else {
            result = [runUntilCell(newId)];
        }
    }
    return result;
}

int findNextSmallestId(map[int, &AnyType] cells, int oldId) {
    int maxFound = 0;
    for (id <- cells) {
        if (id > maxFound && id < oldId) {
            maxFound = id;
        }
    }
    return maxFound;
}

list[Msg] migrateCallystoMsg(
    start[Notebook] _, start[Notebook] _, Model _, Model newModel, msg: runCell(int id)) {
    list[Msg] result = [msg];
    if (id notin newModel.cells) {
        result = [];
    }
    return result;
}

NestedWord nesting(runCell(_), start[Notebook] _, Model m) = plain();
NestedWord nesting(runAll(), start[Notebook] _, Model m) = open();
NestedWord nesting(runUntilCell(_), start[Notebook] _, Model m) = open();
NestedWord nesting(finishRun(), start[Notebook] _, Model m) = close();

start[Notebook] parseCell(start[Notebook] notebook, str region, str text) {
    if (region == "") {
        return parse(#start[Notebook], text);
    }
    // "+python" or "+markdown": a new cell at the end, after the highest id
    if (/^\+<kind:.*>$/ := region) {
        int newId = ( 0 | max(it, toInt("<cell.id>")) | Cell cell <- notebook.top.cells ) + 1;
        return parse(#start[Notebook], "<notebook>\n[<newId>] {<kind>} £ <text>£");
    }
    int id = toInt(region);
    AnyText newText = parse(#AnyText, text);
    return
        visit(notebook) {
            case Cell cell   => visit(cell) {
                                    case AnyText _ => newText
                                } when toInt("<cell.id>") == id
        }
    ;
}

public DSLContract[Model, start[Notebook]] spaceTimeContract
    = dslcontract(
          // Basic Dsl feature
          #start[Notebook], #Model, init, update, view,
          compareView = compare,
          migrateModel = migrateCallystoModel,
          migrateMsg = migrateCallystoMsg,
          nesting=nesting,
          // == Visual help
          parseRegion = parseCell
      );

App[STModel[Model, start[Notebook]]] CallystoSpaceTimeApp()
    = spacetime("Callysto", example(), spaceTimeContract, staticRoot,
                addCss = [callystoCss],
                imageDir = demos + "callysto/images/");
