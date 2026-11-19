// Collapsible and resizable panels for the SpaceTime view.
//
// This is deliberately kept out of the Salix model: how the panels are laid out is not
// part of the program's state, and at the meta level a layout click would otherwise be
// recorded as a step of the inner SpaceTime's trace. Salix only patches attributes that
// change between two renderings, so the classes and inline sizes set here survive
// re-renders: the view never sets `style` on a panel, and its `class` never changes.
//
// The view marks what this script acts on:
//   [data-st-toggle]     a button inside a panel; collapses or expands that panel
//   [data-st-gutter]     a handle between two zones; dragging it resizes the zone before
//                        it, the zone after it takes whatever is left. The value is the
//                        direction in which it resizes: "col" or "row".

(function () {
  // Cytoscape only redraws on a window resize, so tell it when a zone changed size.
  function relayout() { window.dispatchEvent(new Event("resize")); }

  document.addEventListener("click", function (e) {
    var t = e.target.closest("[data-st-toggle]");
    if (!t) return;
    var panel = t.closest(".st-panel");
    if (!panel) return;
    panel.classList.toggle("st-collapsed");
    t.setAttribute("aria-expanded", String(!panel.classList.contains("st-collapsed")));
    relayout();
  });

  document.addEventListener("mousedown", function (e) {
    var g = e.target.closest("[data-st-gutter]");
    if (!g || e.button !== 0) return;
    var before = g.previousElementSibling;
    if (!before) return;
    var horizontal = g.getAttribute("data-st-gutter") === "col";
    var start = horizontal ? e.clientX : e.clientY;
    var size = horizontal ? before.getBoundingClientRect().width
                          : before.getBoundingClientRect().height;
    var container = g.parentElement.getBoundingClientRect();
    var max = (horizontal ? container.width : container.height) - 60;
    e.preventDefault();
    document.body.classList.add(horizontal ? "st-dragging-col" : "st-dragging-row");

    function move(ev) {
      var d = (horizontal ? ev.clientX : ev.clientY) - start;
      var s = Math.max(60, Math.min(max, size + d));
      // still allowed to shrink, so a zone can never push the page past the window
      before.style.flex = "0 1 " + s + "px";
      relayout();
    }
    function up() {
      document.removeEventListener("mousemove", move);
      document.removeEventListener("mouseup", up);
      document.body.classList.remove("st-dragging-col", "st-dragging-row");
      relayout();
    }
    document.addEventListener("mousemove", move);
    document.addEventListener("mouseup", up);
  });

  // Double-clicking a handle gives both zones their default share again.
  document.addEventListener("dblclick", function (e) {
    var g = e.target.closest("[data-st-gutter]");
    if (!g || !g.previousElementSibling) return;
    g.previousElementSibling.style.flex = "";
    relayout();
  });
})();
