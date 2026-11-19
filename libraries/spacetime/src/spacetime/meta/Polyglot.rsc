module spacetime::meta::Polyglot

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::meta::Compose;

import salix::Core;
import salix::HTML;
import salix::App;

import List;

data Msg
    = importVar(str name)
    | exportVar(str name, value v)
    | msgVar(str name, value v)
    ;

data PolyglotModel = model(map[str, value] bindings, list[value] models);

DSLContract[PolyglotModel, list[value]] polyglotCompose(
    list[Part] parts,
    Assembly assemble = sections([p.name | Part p <- parts])) {
    
    list[int] ids = index(parts);
    map[str, int] at = ( parts[i].name : i | int i <- ids );

    DSLContract[list[value], list[value]] composeContract = compose(parts, assemble = assemble);
    
    PolyglotModel init(list[value] codes) {
        return model((), composeContract.init(codes));
    }
    

    PolyglotModel polyUpdate(msg: part(str n, importVar(str name)), list[value] codes, PolyglotModel rtss) {
        // TODO
        return rtss;
    }
    PolyglotModel polyUpdate(msg: part(str n, exportVar(str name, value v)), list[value] codes, PolyglotModel rtss) {
        rtss.bindings[name] = v;
        Msg m = msgVar(name, v);
        for (p <- at, p != n) { // we dispatch msg on all others
            int i = at[p];
            rtss.models[i] = mapCmds(wrap(n), value() { return parts[i].contract.update(m, codes[i], rtss.models[i]); });
        }
        return rtss;
    }
    
    PolyglotModel polyUpdate(msg: part(str n, Msg m), list[value] codes, PolyglotModel rtss) {
        rtss.models = composeContract.update(msg, codes, rtss.models);
        return rtss;
    }
    
    
    PolyglotModel polyUpdate(Msg m, list[value] codes, PolyglotModel rtss) {
        // Fallback
        return rtss;
    }
    
    void view(list[value] codes, PolyglotModel rtss) = composeContract.view(codes, rtss.models);
    
    void compareView(list[value] oldCodes, list[value] newCodes, PolyglotModel old, PolyglotModel new)
        = composeContract.compareView(oldCodes, newCodes, old.models, new.models);
    
    return
        dslcontract(
            #list[value],#PolyglotModel, init, polyUpdate, view,
            compareView = compareView,
            //typeCheck = composeContract.typeCheck,
            //migrateModel = composeContract.migrateModel,
            //migrateMsg = composeContract.migrateMsg,
            parseRegion = composeContract.parseRegion,
            editor = composeContract.editor
        );
}

@synopsis{Subscriptions of all parts, each routed to its own part.}
Subs[PolyglotModel] composeSubs(list[Part] parts)
  = list[Sub](PolyglotModel rtss) {
      return [ *mapSubs(wrap(parts[i].name), rtss.models[i], parts[i].subs) | int i <- index(parts) ];
    };

@synopsis{The SpaceTime web app around several DSLs sharing one trace.}
App[STModel[PolyglotModel, list[value]]] spacetimePolyglotCompose(str appId, list[Part] parts, loc static,
                                                       list[str] addCss = [],
                                                       Assembly assemble = sections([ p.name | Part p <- parts ]))
  = spacetime(appId, [ p.code | Part p <- parts ], polyglotCompose(parts, assemble = assemble), static,
              addCss = ["/spacetime/meta/compose.css"] + addCss,
              subs = composeSubs(parts));
