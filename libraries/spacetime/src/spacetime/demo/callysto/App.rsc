module spacetime::demo::callysto::App

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::callysto::Callysto;

import ParseTree;
import String;
import Set;
import Map;
import List;
import util::Math;
import util::Maybe;
import IO;
import util::ShellExec;

// kernelState: the kernel snapshot this model corresponds to
data Model = model(map[int, CellContent] cells, map[CellType, PID] kernels, map[int, Output] outputs, int kernelState);

Model initialModel = model((), (), (), 0);

data Msg
    = runCell(int id)
    | runUntilCell(int id)
    | runAll()
    | finishRun() // placeholder for better way to do this
    ;

alias Output = str;
data CellContent = content(CellType cellType, str text);
data CellType
    = markdown()
    | python()
    ;

Model init(start[Notebook] notebook) {
    Model model = initialModel;
    model.kernels[python()]
        = createProcess(
              demos + "callysto/py_env/bin/python",
              workingDir = demos + "callysto/",
              args = ["kernel_wrapper.py"]
          );
    
    // TODO: think about this later
    model.kernels[markdown()] = -1;
    model = registerCells(notebook, model);
    return model;
}

Model registerCells(start[Notebook] notebook, Model model) {
    for (Cell cell <- notebook.top.cells) {
        CellContent cellContent = unpackCell(cell);
        model.cells[toInt("<cell.id>")] = cellContent;
    }
    return model;
}

CellContent unpackCell(Cell cell) {
    switch(cell.content[0]) {
        case PythonCell py:
            return content(python(), "<py.text>");
        case MarkdownCell md:
            return content(markdown(), "<md.text>");
        default:
            throw "Unknown cell type";
    }
}

Model update(msg: runCell(int id), start[Notebook] notebook, Model model) {
    CellContent cell = model.cells[id];
    switch(cell.cellType) {
        case python(): {
            tuple[Output output, int state] result = executeCell(model.kernels[python()], model.kernelState, cell.text);
            model.outputs[id] = result.output;
            model.kernelState = result.state;
        }
        case markdown():
            // TODO: handle md rendering?
            model.outputs[id] = cell.text;
    }
    return model;
}

tuple[Output, int] executeCell(PID kernel, int fromState, str code) {
    // send a marker for the end of the cell; linebreak to flush IO
    writeTo(kernel, ":goto(<fromState>)\n<code>\n:end\n");
    str response = "";
    while (true) {
        response += readWithWait(kernel, 10);
        if (/^<output:[\s\S]*>\n::callysto-snapshot <state:[0-9]+>::\s*$/ := response) {
            return <output, toInt(state)>;
        }
        if (!isAlive(kernel)) {
            throw "Python kernel died: <readEntireErrStream(kernel)>";
        }
    }
    throw "unreachable";
}

Model update(msg: runUntilCell(int id), start[Notebook] notebook, Model model) {
    for (i <- [1..id + 1]) {
        do(send(runCell(i)));
    }
    do(send(finishRun())); // samll stepish thing because we need a msg to close the step
    return model;
}

Model update(msg: runAll(), start[Notebook] notebook, Model model) {
    for (i <- sort(toList(domain(model.cells)))) {
        do(send(runCell(i)));
    }
    do(send(finishRun()));
    return model;
}

Model update(msg: finishRun(), start[Notebook] _, Model model) =model;

// Without spacetime: nobody applies code edits, so the cells are read-only
void plainView(start[Notebook] notebook, Model model) {
    notebookView(notebook, model, false);
}

void notebookView(start[Notebook] notebook, Model model, bool editable) {
    div(class("cy-notebook"), ( ){
        div(class("cy-toolbar"), ( ){
            button(onClick(runAll()), "Run all");
            });
        for (Cell cell <- notebook.top.cells) {
            int id = toInt("<cell.id>");
            CellContent c = unpackCell(cell);
            str kind = c.cellType is python ? "python" : "markdown";
            div(class("cy-cell cy-<kind>"), ( ){
                div(class("cy-cell-head"), ( ){
                    span(class("cy-prompt"), "[<id>]");
                    span(class("cy-kind"), kind);
                    button(onClick(runCell(id)), "Run");
                    button(onClick(runUntilCell(id)), "Run until here");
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
        
        // adding a cell is a code edit too
        if (editable) {
            div(class("cy-toolbar"), ( ){
                button(onClick(codeEdit("+python", "")), "+ Python");
                button(onClick(codeEdit("+markdown", "")), "+ Markdown");
                });
        }
        });
}


start[Notebook] example() = parse(#start[Notebook], demos + "callysto/example.callysto");

str callystoCss = "/spacetime/demo/callysto/callysto.css";

public DSLContract[Model, start[Notebook]] plainContract
    = dslcontract(#start[Notebook], #Model, init, update, plainView);

App[Model] CallystoWebApp()
    = webApp(plainApp("Callysto", example(), plainContract, css = [callystoCss]), staticRoot);
