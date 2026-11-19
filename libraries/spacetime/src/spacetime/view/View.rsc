module spacetime::view::View

import salix::HTML;
import salix::Core;
import IO;
import String;
import List;
import util::Maybe;
import ValueIO;

import spacetime::VM;
import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::view::Cyto;
import spacetime::view::Step;
import spacetime::view::TraceCache;

// Handled by layout.js, not STUpdate: the layout is not part of the program's state
void panelToggle() = button(class("st-toggle"), attribute("data-st-toggle", ""),
                            title("Collapse / expand"), "▾");

// dir "col" resizes the width of the zone before it, "row" its height
void gutter(str dir) = div(class("st-gutter"), attribute("data-st-gutter", dir));

// `level` is the meta level; two views at the same level need their own traceName
void STView(STModel[&RTS,&Code] model, int level = 0,
            str traceName = level == 0 ? "trace" : "trace<level>") {
  RState[&RTS,&Code] shown = selectedState(model);
  bool live = isLive(model);
  bool mirror = onLiveCounterpart(model);
  bool inDraft = model.selected in draftNodes(model.draft);
  // any other state is a snapshot: its view renders, but what it sends is ignored
  Msg(Msg) toApp = acceptsInput(model) ? Msg::subMessage : Msg::snapshotMessage;

  div(class("st-app"), () {

    div(class("st-header"), () {
      h1("SpaceTime");
      span(class("st-sub"), "interactive state-space explorer");
      div(class("st-image"), () {
        input(\type("text"), \value(model.imageName), onChange(setImageName));
        button(onClick(saveImage()), "Save image");
        select(onChange(selectImage), () {
          option(\value(""), selected(model.imageToLoad == ""), "— saved images —");
          for(str f <- savedImages(model.imageDir)){
            option(\value(f), selected(f == model.imageToLoad), "<f> (<fileSize(model.imageDir + f)>)");
          }
        });
        button(onClick(loadImage()), disabled(model.imageToLoad == ""), "Load image");
        if("save" in model.status){
          span(class("st-badge-error"), "Save Error");
        }
        if("load" in model.status){
          span(class("st-badge-error"), "Load Error");
        }
      });
    });

    div(class("st-top"), () {
      div(class("st-panel"), () {
        div(class("st-panel-head"), () {
          panelToggle();
          h2("Application");
          if("parse" in model.status){
            span(class("st-badge-error"), "Parsing Error");
          }
          if("typecheck" in model.status){
            span(class("st-badge-error"), "Type Checking Error");
          }
          if("migration" in model.status){
            span(class("st-badge-error"), "Migration Error");
          }
          if("unsafe" in model.status){
            span(class("st-badge-error"), "No safe point to migrate from");
          }
          if("state parse" in model.status){
            span(class("st-badge-error"), "Model Parsing Error");
          }
          if("invalid state" in model.status){
            span(class("st-badge-error"), "Not a model of this program");
          }
          if("unsafe state" in model.status){
            span(class("st-badge-error"), "Not a safe point: the model cannot be set here");
          }
          if("draft" in model.status){
            span(class("st-badge-error"), "Commit or discard the draft before setting the model");
          }
          if(just(_) := model.pendingCode){
            span(class("st-badge"), "code change waiting for a safe point");
          }
          if(live){
            span(class("st-badge"), "#<model.selected>, live");
          } else if(mirror){
            span(class("st-badge"), "#<model.selected>, draft view of live #<model.trace.head>");
            button(onClick(goLive()), "Go live");
          } else {
            span(class("st-badge"), "#<model.selected>, live at #<model.trace.head>");
            button(onClick(goLive()), "Go live");
            if(!inDraft){
              button(onClick(resumeHere()), "Resume here");
            }
          }
          if(!inDraft){
            button(onClick(toggleStateEditor()), model.stateEditor ? "Hide model" : "Edit model");
          }
          span(class(model.paused ? "st-status paused" : "st-status"),
               model.paused ? "paused" : "running");
          button(onClick(pause()), model.paused ? "Run" : "Pause");
        });
        div(class("st-panel-body"), () {
          if(model.stateEditor && !inDraft){
            str src = (just(<int at, str s>) := model.stateSource && at == model.selected)
                    ? s : printModel(shown.rts);
            bool canSet = model.draft == nothing() && isSafe(model, shown);
            div(class("st-state-edit"), () {
              div(class("st-half-label"), "Model of #<model.selected>");
              textarea(class("st-code"), spellcheck(false), \value(src), onInput(stateSourceEdit));
              button(onClick(setState(src)), disabled(!canSet),
                     title(canSet ? "Replace the model of this state"
                                  : model.draft != nothing() ? "Commit or discard the draft first"
                                  : "Not a safe point"),
                     "Set state");
            });
          }
          if(just(int toCompareWith) := shown.align){
            RState[&RTS,&Code] other = stateAt(model, toCompareWith);
            mapView(toApp, shown.rts, partial(model.dslContract.compareView, other.code, shown.code, other.rts));
          } else{
            mapView(toApp, shown.rts, partial(model.dslContract.view, shown.code));
          }
        });
      });

      gutter("col");

      div(class("st-panel"), () {
        div(class("st-panel-head"), () {
          panelToggle();
          h2("Source code");
          if(just(<int at, _>) := model.unapplied){
            span(class("st-badge"), at == model.selected ? "edited, not applied" : "edit on #<at> not applied");
            button(onClick(runMigration()), "Migrate");
          }
          if(just(Draft[&RTS,Msg,&Code] d) := model.draft){
            span(class("st-badge"), "draft from #<d.base>");
            button(onClick(commitDraft()), "Commit");
            button(onClick(discardDraft()), "Discard");
          }
        });
        div(class("st-panel-body st-flush"), () {
          // an aligned state is shown next to its counterpart, read-only
          if(just(int alignedWith) := shown.align){
            div(class("st-split"), () {
              div(class("st-half"), () {
                div(class("st-half-label"), "#<model.selected>");
                model.dslContract.editor(shownCode(model), traceName, false);
              });
              div(class("st-half"), () {
                div(class("st-half-label"), "aligned with #<alignedWith>");
                model.dslContract.editor(stateAt(model, alignedWith).code, "<traceName>-aligned", true);
              });
            });
          } else {
            model.dslContract.editor(shownCode(model), traceName, false);
          }
        });
      });
    });

    gutter("row");

    // A folded step is one node standing for its last state; an opened one is a box.
    // Everything but the draft, head, selection and compared state comes from the cache.
    TraceCache[&RTS,Msg,&Code] tc = currentCache(model);
    str shownAs(int i) = "<tc.shownAs[i] ? i>";
    str shownAsId(str i) = shownAs(toInt(i));
    // the branch roots (branch migration or state edit) hidden in the selected node
    set[str] discardable = { "<n>" | int n <- tc.migrated + tc.stateEdited, shownAs(n) == shownAs(model.selected) };
    bool inStep = expandedSteps(tc.stacks[model.selected] ? [], model.expanded) != [];
    bool folded = (tc.shownAs[model.selected] ? model.selected) in tc.groupLast;

    div(class("st-panel st-trace"), () {
      div(class("st-panel-head"), () {
        panelToggle();
        h2("Trace");
        span(class("st-badge"), inDraft ? "draft state"
                              : isLeaf(model.trace, model.selected) ? "leaf state"
                              : "has successors");
        if(tc.groupLast != () || tc.boxes != ()){
          button(onClick(stepPrev()), title("Previous step"), "◀");
          button(onClick(stepNext()), title("Next step"), "▶");
          button(onClick(stepIn()), disabled(!folded), title("Open this step"), "Step in");
          button(onClick(stepOut()), disabled(!inStep), title("Fold the step around this one"), "Step out");
        }
        for(str n <- discardable){
          button(onClick(discardBranch(n)), "Discard branch");
        }
      });
      div(class("st-panel-body st-flush"), () {
        lcyto(traceName, tc.edges,
              event=onNodeClick(selectState),
              width="100%", height="100%", min_height="100%",
              highlight=shownAs(model.selected),
              nodes={shownAs(model.trace.head), shownAs(0)},
              nodeClasses=tc.classes
                         + { <shownAs(i), "draft"> | int i <- draftNodes(model.draft) }
                         + { <shownAsId(n), "draftmigrated"> | n <- draftMigratedNodes(model.draft) }
                         + { <shownAs(j), "compared"> | just(int j) := shown.align }
                         + { <shownAs(model.trace.head), "head"> },
              positions=tc.positions,
              labels=tc.labels,
              boxes={ <boxName(b), tc.boxes[b].label, parentBox(tc.boxes[b].parent)> | StepId b <- tc.boxes },
              parents=tc.parents);
      });
    });
  });
}

str parentBox(just(StepId p)) = boxName(p);
str parentBox(nothing()) = "";

void STCompareView(STModel[&RTS,&Code] old, STModel[&RTS,&Code] new, int level = 1) {
  div(class("st-split"), () {
    div(class("st-half"), () {
      div(class("st-half-label"), "aligned state");
      mapView(Msg::snapshotMessage, old, void(STModel[&RTS,&Code] m) {
        STView(m, level = level, traceName = "trace<level>aligned");
      });
    });
    div(class("st-half"), () {
      div(class("st-half-label"), "this state");
      STView(new, level = level);
    });
  });
}

@synopsis{The model in Rascal value syntax, as `modelType` reads it back.}
str printModel(value v){
  str s = "<[v]>"; // inside a list, a string is printed with its quotes
  return substring(s, 1, size(s) - 1);
}

str fileSize(loc file) {
  int n = getFileLength(file);
  return n < 1000 ? "<n> B" : "<(n + 500) / 1000> kB";
}

list[str] savedImages(loc dir) = exists(dir) ? sort([ f | str f <- listEntries(dir), isFile(dir + f), f != ".gitignore" ]) : [];
