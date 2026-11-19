module spacetime::view::Cyto

import salix::App;
import salix::HTML;
import salix::Node;
import salix::Core;
import salix::Index;

import lang::json::IO;
import List;
import Set;

Attr onNodeClick(Msg(str) f) = event("nodeClick", targetValue(f));

str initCode(str key) =
    "var cy_<key> = cytoscape({container: document.getElementById(\'cyto_<key>\')});
    '$salix.registerAlien(\'<key>\', edits =\> $cytopatch_<key>(cy_<key>, edits));";

@doc{A cytoscape stylesheet entry: a selector plus css-like properties.
All of cytoscape's style properties are available here, so node/edge colour,
shape, arrows, line-style, ... are fully controllable from Rascal.}
data CytoStyle = cytoStyle(str selector, map[str,str] props);

@doc{Default look for a trace graph; pass your own list to lcyto(stylesheet=...).}
list[CytoStyle] defaultTraceStyle() = [
  cytoStyle("node", (
    "label": "data(label)",
    "text-valign": "center",
    "text-halign": "center",
    "font-size": "11px",
    "font-weight": "600",
    "color": "#1c2430",
    "width": "30px",
    "height": "30px",
    "background-color": "#ffffff",
    "border-width": "2px",
    "border-color": "#c6d6e4")),
  // a safe point, where the code may be changed: a faint green fill, which the classes
  // below (migrated, draft, current) override, as they say more
  cytoStyle("node.safe", (
    "background-color": "#eef7f1")),
  cytoStyle("edge", (
    "label": "data(label)",
    "curve-style": "bezier",
    "width": "2px",
    "line-color": "#c6d6e4",
    "target-arrow-color": "#c6d6e4",
    "target-arrow-shape": "triangle",
    "arrow-scale": "0.9",
    "font-size": "9px",
    "color": "#6b7686",
    "text-background-color": "#ffffff",
    "text-background-opacity": "1",
    "text-background-padding": "2px")),
  cytoStyle("node.migrated", (
    "background-color": "#f7e9c9",
    "border-color": "#d99a2b")),
  // a code change during the live run: the same amber as a migration, but only on the
  // border, since it does not start a branch
  cytoStyle("node.inlinemigrated", (
    "background-color": "#fffaf0",
    "border-color": "#d99a2b")),
  // a state edit: the user replaced the model. Violet, filled when it starts a branch,
  // only on the border when it is one more step of the live run
  cytoStyle("node.stateedited", (
    "background-color": "#ece4f7",
    "border-color": "#7d55c7")),
  cytoStyle("node.inlinestateedited", (
    "background-color": "#faf7fe",
    "border-color": "#7d55c7")),
  cytoStyle("node.draft", (
    "background-color": "#ffffff",
    "border-color": "#9aa7b8",
    "border-style": "dashed",
    "color": "#6b7686",
    "opacity": "0.75")),
  // the draft's own migration node: amber like a committed one, but still provisional
  cytoStyle("node.draftmigrated", (
    "background-color": "#fdf3e0",
    "border-color": "#d99a2b",
    "border-style": "dashed",
    "border-width": "3px",
    "color": "#8a6d3b",
    "opacity": "0.9")),
  // where the program is running; when that is also the selection, `node.current`
  // below takes over, and the header says "live" instead
  cytoStyle("node.head", (
    "border-color": "#2e9d5b",
    "border-width": "4px",
    "border-style": "solid",
    "opacity": "1")),
  // the counterpart of the selected state: only the border changes, so the fill still
  // tells whether it is a plain, migrated or draft state
  cytoStyle("node.compared", (
    "border-color": "#023963",
    "border-width": "4px",
    "border-style": "double",
    "opacity": "1")),
  cytoStyle("node.current", (
    "background-color": "#023963",
    "border-color": "#e2574c",
    "border-width": "3px",
    "color": "#ffffff")),
  cytoStyle("node:selected", (
    "border-color": "#6b7686")),
  // a collapsed step: one node for several messages, named below it. Its label is on
  // the background, not on the node, so it keeps the text colour when it is selected.
  cytoStyle("node.group", (
    "color": "#1c2430",
    "shape": "round-rectangle",
    "width": "40px",
    "border-width": "3px",
    "border-style": "double",
    "text-valign": "bottom",
    "text-margin-y": "4px",
    "font-weight": "500",
    "font-size": "10px",
    "text-wrap": "ellipsis",
    "text-max-width": "76px")),
  // an expanded step, drawn around what it contains
  cytoStyle("node.box", (
    "shape": "round-rectangle",
    "background-color": "#023963",
    "background-opacity": "0.04",
    "border-width": "1px",
    "border-style": "dashed",
    "border-color": "#9aa7b8",
    "padding": "10px",
    "text-valign": "top",
    "text-halign": "center",
    "font-size": "10px",
    "font-weight": "500",
    "color": "#6b7686"))
];

@synopsis{Boxes ordered so that every box comes after the box it is in.}
private list[tuple[str, str, str]] sortBoxes(rel[str, str, str] boxes) {
  list[tuple[str, str, str]] done = [];
  set[str] placed = {""};
  rel[str, str, str] todo = boxes;
  while (todo != {}) {
    rel[str, str, str] ready = { b | b <- todo, b[2] in placed };
    if (ready == {}) {
      // a parent that is not a box: put the rest at the top rather than loop
      ready = todo;
    }
    done += sort(toList(ready));
    placed += ready<0>;
    todo -= ready;
  }
  return done;
}

private list[value] styleJSON(list[CytoStyle] ss)
  = [ ("selector": s.selector, "style": s.props) | CytoStyle s <- ss ];

@doc{Patch function for a styled cytoscape alien.
Every extra key arrives as its own setExtra edit, and only *changed* keys are sent,
so the state is cached per graph and the layout is only re-run when the graph itself changed.}
private str lcytoScript(str name, Attr event) =
  "window.$cystate_<name> = {graph: [], nodes: [], cystyle: [], nodeclasses: [], positions: [], labels: [], boxes: [], parents: [], highlight: \"\", handler: \'<asJSON(event.handler)>\'};
  'function $cytorender_<name>(cy, S, relayout) {
  '  var ncls = {}, seen = {}, g = {elements: []};
  '  var col = {}, lane = {}, lbl = {}, par = {};
  '  for (const r of S.nodeclasses) { (ncls[r[0]] = ncls[r[0]] || []).push(r[1]); }
  '  for (const r of S.positions) { col[r[0]] = r[1]; lane[r[0]] = r[2]; }
  '  for (const r of (S.labels || [])) { lbl[r[0]] = r[1]; }
  '  for (const r of (S.parents || [])) { par[r[0]] = r[1]; }
  '  // boxes (compound nodes) go first, so that their content can refer to them
  '  for (const b of (S.boxes || [])) {
  '    seen[b[0]] = true;
  '    let data = {id: b[0], label: b[1]};
  '    if (b[2]) { data.parent = b[2]; }
  '    g.elements.push({data: data, classes: \'box\'});
  '  }
  '  function node(id) {
  '    if (seen[id]) return;
  '    seen[id] = true;
  '    let data = {id: id, label: (id in lbl) ? lbl[id] : id};
  '    if (id in col) { data.col = col[id]; data.lane = lane[id]; }
  '    if (id in par) { data.parent = par[id]; }
  '    g.elements.push({data: data, classes: (ncls[id] || []).join(\' \')});
  '  }
  '  for (const n of S.nodes) { node(n); }
  '  for (const t of S.graph) {
  '    let a = t[0], label = t[1], b = t[2];
  '    node(a); node(b);
  '    g.elements.push({data: {id: \'e\' + a + \'_\' + b, source: a, target: b, label: label}});
  '  }
  '  g.style = S.cystyle.map(s =\> ({selector: s.selector, style: s.style}));
  '  cy.json(g);
  '  cy.nodes().removeClass(\'current\');
  '  if (S.highlight) { cy.getElementById(S.highlight).addClass(\'current\'); }
  '  // The column and lane of each node are graph information from Rascal; the preset
  '  // layout turns them into geometry. It runs on every render so positions always
  '  // match the data, but only refits the viewport when the graph itself changed.
  '  // Not animated: a click should show its result at once.
  '  cy.maxZoom(2);
  '  cy.layout({name: \'preset\',
  '             positions: n =\> ({x: (n.data(\'col\') || 0) * 80, y: (n.data(\'lane\') || 0) * 60}),
  '             fit: relayout, padding: 24, animate: false}).run();
  '}
  'function $cytopatch_<name>(cy, patch) {
  '  var S = window.$cystate_<name>;
  '  if (!S.bound) {
  '    // bind once: cy.on is a delegated core listener, it survives cy.json()
  '    // re-binding per patch would send one selectState per past render.
  '    // The handler is read at click time: it arrives as an extra, because salix
  '    // never patches inside an alien, so this script keeps its first rendering.
  '    S.bound = true;
  '    cy.on(\'click\', \'node\', function(evt){
  '       // a box is not a state: clicking it selects nothing
  '       if (evt.target.hasClass(\'box\')) { return; }
  '       $salix.send(JSON.parse(S.handler), {target: {value: evt.target.id()}});
  '    });
  '  }
  '  var relayout = false;
  '  for (const e of (patch.edits || [])) {
  '    if (e.type === \'setExtra\') {
  '      S[e.name] = e.extra;
  '      if ([\'graph\', \'nodes\', \'positions\', \'boxes\', \'parents\'].includes(e.name)) { relayout = true; }
  '    }
  '  }
  '  $cytorender_<name>(cy, S, relayout);
  '}";



@doc{Labelled trace graph, with Rascal-side control over the presentation.

  stylesheet    the full cytoscape stylesheet (see defaultTraceStyle)
  highlight     id of the node to mark with class 'current' (and select)
  nodes         extra node ids to show, e.g. isolated states not yet in any edge
  nodeClasses   <nodeId, className> pairs, styled by 'node.className' rules
  positions     <nodeId, column, row> triples: cytoscape's preset layout places nodes
                on that grid
  labels       <nodeId, label> pairs; a node without one is labelled with its id
  boxes         <boxId, label, parentBoxId> triples: boxes drawn around nodes (compound
                nodes, class 'box'), parentBoxId being "" at the top. Clicking a box
                sends nothing.
  parents       <nodeId, boxId> pairs: the box each node is directly in}
void lcyto(str name, rel[str, str, str] graph, Attr event=null(),
           str width="200px", str height="200px", str min_height="200px",
           list[CytoStyle] stylesheet = defaultTraceStyle(),
           str highlight = "",
           set[str] nodes = {},
           rel[str, str] nodeClasses = {},
           rel[str, int, int] positions = {},
           rel[str, str] labels = {},
           rel[str, str, str] boxes = {},
           rel[str, str] parents = {}) {

  map[str, value] state = (
    "graph": graph, 
    "nodes": [ n | str n <- nodes ],
    "cystyle": styleJSON(stylesheet),
    "nodeclasses": [ [n, c] | <str n, str c> <- nodeClasses ],
    "positions": [ [n, col, row] | <str n, int col, int row> <- positions ],
    "labels": [ [n, l] | <str n, str l> <- labels ],
    // outer boxes first: a box can only refer to a parent that already exists
    "boxes": [ [b, l, p] | <str b, str l, str p> <- sortBoxes(boxes) ],
    "parents": [ [n, b] | <str n, str b> <- parents ],
    "highlight": highlight,
    "handler": asJSON(event.handler)
  );
  
  withExtra(state, () {
    div(class("salix-alien"), id(name), attr("onclick", initCode(name)), () {
        script(src("https://cdn.jsdelivr.net/npm/cytoscape@3.23.0/dist/cytoscape.umd.js"));
        script(lcytoScript(name, event));
        div(style(("width": width, "height": height, "min-height": min_height)), id("cyto_" + name));
    });
  });
  
}
