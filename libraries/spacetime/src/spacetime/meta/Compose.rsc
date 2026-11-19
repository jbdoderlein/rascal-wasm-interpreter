module spacetime::meta::Compose


import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;

import salix::Core;
import salix::HTML;
import salix::App;

import List;
import Exception;

data Msg = part(str name, Msg msg);


data Part = dsl(str name, DSLContract[value,value] contract, value code,
                Subs[value] subs = list[Sub](value _) { return []; });


@synopsis{A part's message as a message of the composition. A code edit from the part's view
stays a code edit (the VM acts on it), of the region `<name>/<region>` (see `parseRegion`).}
Msg(Msg) wrap(str name) = Msg(Msg m) {
  if (codeEdit(str region, str source) := m) {
    return codeEdit("<name>/<region>", source);
  }
  return part(name, m);
};


alias Assembly = void(map[str, void()]);


Assembly sections(list[str] order) = void(map[str, void()] views) {
  for (str n <- order) {
    div(class("st-part"), () {
      div(class("st-part-label"), n);
      views[n]();
    });
  }
};

DSLContract[list[value], list[value]] compose(list[Part] parts,
                                              Assembly assemble = sections([ p.name | Part p <- parts ])) {
  list[int] ids = index(parts);
  map[str, int] at = ( parts[i].name : i | int i <- ids );

  list[value] init(list[value] codes)
    = [ mapCmds(wrap(parts[i].name), value() { return parts[i].contract.init(codes[i]); }) | int i <- ids ];

  list[value] update(Msg msg, list[value] codes, list[value] rtss) {
    if (part(str n, Msg m) := msg, n in at) {
      int i = at[n];
      rtss[i] = mapCmds(wrap(n), value() { return parts[i].contract.update(m, codes[i], rtss[i]); });
    }
    return rtss;
  }

  void() partView(int i, list[value] codes, list[value] rtss)
    = void() { mapView(wrap(parts[i].name), rtss[i], void(value r) { parts[i].contract.view(codes[i], r); }); };

  void() partCompare(int i, list[value] oldCodes, list[value] newCodes, list[value] old, list[value] new)
    = void() { mapView(wrap(parts[i].name), <old[i], new[i]>, void(tuple[value, value] p) { parts[i].contract.compareView(oldCodes[i], newCodes[i], p[0], p[1]); }); };

  void view(list[value] codes, list[value] rtss) = assemble(( parts[i].name : partView(i, codes, rtss) | int i <- ids ));

  void compareView(list[value] oldCodes, list[value] newCodes, list[value] old, list[value] new)
    = assemble(( parts[i].name : partCompare(i, oldCodes, newCodes, old, new) | int i <- ids ));

  // one tab per part
  void editor(list[value] codes, str key, bool ro) {
    div(class("st-tabs"), () {
      for (int i <- ids) {
        str tabId = "<key>-tab-<parts[i].name>";
        input(\type("radio"), name("<key>-tabs"), id(tabId), checked(i == 0));
        label(\for(tabId), parts[i].name);
        div(class("st-tab-body"), () {
          codeArea(parts[i].contract.printer(codes[i]), ro, onEdit = partial(regionEdit, parts[i].name));
        });
      }
    });
  }

  bool typeCheck(list[value] codes) = !any(int i <- ids, !parts[i].contract.typeCheck(codes[i]));

  // only the parts whose code changed are migrated
  list[value] migrateModel(list[value] old, list[value] new, list[value] rtss)
    = [ old[i] == new[i] ? rtss[i] : parts[i].contract.migrateModel(old[i], new[i], rtss[i]) | int i <- ids ];

  list[Msg] migrateMsg(list[value] old, list[value] new, list[value] oldRts, list[value] newRts, Msg msg) {
    if (part(str n, Msg m) := msg, n in at, old[at[n]] != new[at[n]]) {
      int i = at[n];
      return [ part(n, x) | Msg x <- parts[i].contract.migrateMsg(old[i], new[i], oldRts[i], newRts[i], m) ];
    }
    return [msg];
  }

  // a tab edits the code of its part only; `<name>/<region>` is a region of the part
  list[value] parseRegion(list[value] codes, str region, str text) {
    if (/^<n:[^\/]*>\/<sub:.*>$/ := region, n in at) {
      codes[at[n]] = parts[at[n]].contract.parseRegion(codes[at[n]], sub, text);
    } else if (region in at) {
      codes[at[region]] = parts[at[region]].contract.parser(text);
    } else {
      throw ParseError(|compose:///|);
    }
    return codes;
  }

  return dslcontract(#list[value], #list[value], init, update, view,
    compareView = compareView,
    typeCheck = typeCheck,
    migrateModel = migrateModel,
    migrateMsg = migrateMsg,
    parseRegion = parseRegion,
    editor = editor);
}

@synopsis{Subscriptions of all parts, each routed to its own part.}
Subs[list[value]] composeSubs(list[Part] parts)
  = list[Sub](list[value] rtss) {
      return [ *mapSubs(wrap(parts[i].name), rtss[i], parts[i].subs) | int i <- index(parts) ];
    };

@synopsis{The SpaceTime web app around several DSLs sharing one trace.}
App[STModel[list[value], list[value]]] spacetimeCompose(str appId, list[Part] parts, loc static,
                                                       list[str] addCss = [],
                                                       Assembly assemble = sections([ p.name | Part p <- parts ]))
  = spacetime(appId, [ p.code | Part p <- parts ], compose(parts, assemble = assemble), static,
              addCss = ["/spacetime/meta/compose.css"] + addCss,
              subs = composeSubs(parts));
