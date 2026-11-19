module spacetime::meta::IDE

import util::LanguageServer;
import util::Reflective;
import util::IDEServices;

import spacetime::meta::SpaceTimeDSL;
import spacetime::meta::Generate;
import spacetime::meta::Debug;

import Content;
import Message;
import ParseTree;
import Set;

set[LanguageService] spacetimeLanguageServer() = {
    parsing(spacetimeParser(), usesSpecialCaseHighlighting = false),
    analysis(spacetimeAnalysisService, providesImplementations = false),
    build(spacetimeBuildService),
    codeLens(spacetimeCodeLensService),
    inlayHint(spacetimeInlayHintService),
    execution(spacetimeExecutionService)
};

Tree (str, loc) spacetimeParser() = ParseTree::parser(#start[SpaceTimeDSL]);

Summary spacetimeAnalysisService(loc l, start[SpaceTimeDSL] input) {
    Summary s = summary(l);
    s.messages = {<m.at, m> | Message m <- check(input) };
    return s;
}

@synopsis{On save: what the Rascal type checker says about the Rascal code in the program.
Skipped while the analysis has errors, which can make the generated module meaningless.}
Summary spacetimeBuildService(loc l, start[SpaceTimeDSL] input) {
    Summary s = summary(l);
    if (check(input) != {}) {
        return s;
    }
    try {
        s.messages = {<m.at, m> | Message m <- typeCheckProgram(input) };
    }
    catch set[Message] msgs: {
        s.messages = {<m.at, m> | Message m <- msgs };
    }
    return s;
}

@synopsis{Before each `rascal` body: the function it is the body of, i.e. its return type and
the parameters it sees, with the declared `syntax` and `model` types (else `&Code` and `&RTS`).}
list[InlayHint] spacetimeInlayHintService(start[SpaceTimeDSL] input) {
    map[str, str] declared = ( (t is codeType ? "code" : "model") : "<t.declared>" | STType t <- input.top.types );
    str model = declared["model"] ? "&RTS";
    str code = declared["code"] ? "&Code";
    InlayHint signature(STValue val, str ret, str params)
        = hint(val.body.src, params == "" ? typed(ret, model, code) : "<typed(ret, model, code)> (<typed(params, model, code)>)", \type());
    list[InlayHint] hints = [hint(input.top.name.src, "DEBUG inlay", parameter(), atEnd = true)];
    for (STField f <- input.top.fields) {
        if (f is field, f.val is body) {
            str n = "<f.name>";
            hints += [signature(f.val, signatureOf[n].ret, signatureOf[n].params)];
        }
        else if (f is editDistance) {
            hints += [ signature(p.val, editParts["<p.name>"].ret, editParts["<p.name>"].params)
                     | STEditPart p <- f.parts, p.val is body ];
        }
    }
    return hints;
}

data Command
    = runProgram(start[SpaceTimeDSL] program)
    | debugProgram(start[SpaceTimeDSL] program)
    ;

lrel[loc,Command] spacetimeCodeLensService(start[SpaceTimeDSL] input)
    = [<input.src, runProgram(input, title="Run")>, <input.src, debugProgram(input, title="Debug")>];

value spacetimeExecutionService(runProgram(start[SpaceTimeDSL] program))
    = show(program, Content() { return runSpacetime(program); });

value spacetimeExecutionService(debugProgram(start[SpaceTimeDSL] program))
    = show(program, Content() { return spacetimeDebug(program); });

@synopsis{Where the last failed start reported its problems, to clear them on the next one.}
list[loc] reported = [];

value show(start[SpaceTimeDSL] program, Content() app) {
    unregisterDiagnostics(reported);
    reported = [];
    try {
        showInteractiveContent(app());
        return ("result": true);
    }
    catch set[Message] msgs: {
        registerDiagnostics(toList(msgs));
        reported = [ m.at.top | Message m <- msgs ];
        showMessage(error("<program.top.name> did not start: <size(msgs)> problem(s), see the Problems view", program.src));
        return ("result": false);
    }
}

void main() {
    pcfg = getProjectPathConfig(|file:///home/jbdod/CWI/spacetime/|);
    registerLanguage(
        language(
            pcfg,
            "SpaceTime",
            {"stdsl"},
            "spacetime::meta::IDE",
            "spacetimeLanguageServer"
        )
    );
}
