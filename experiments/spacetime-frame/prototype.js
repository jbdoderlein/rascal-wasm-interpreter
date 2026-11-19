// Isolated capability probe. This code is not the production Content adapter.
function prototypeBootstrap(html, initial, nonce) {
  let port, inFlight = false, disposed = false;
  const queue = [];
  const parsed = new DOMParser().parseFromString(html, 'text/html');
  parsed.querySelectorAll('script').forEach(node => node.remove());
  for (const node of parsed.querySelectorAll('*')) {
    for (const attr of [...node.attributes]) if (attr.name.startsWith('on')) node.removeAttribute(attr.name);
  }
  document.body.replaceChildren(...[...parsed.body.childNodes].map(node => document.importNode(node, true)));
  if (!document.querySelector('.st-app[data-rascal-layout=spacetime]')) throw new Error('The layout marker is missing.');
  const alien = document.querySelector('#trace.salix-alien[data-rascal-widget=spacetime-cyto]');
  if (!alien) throw new Error('The widget marker is missing.');
  for (const node of document.querySelectorAll('[style]')) {
    const value = node.getAttribute('style');
    node.removeAttribute('style');
    node.style.cssText = value;
  }
  const state = {graph:[], nodes:[], cystyle:[], nodeclasses:[], positions:[], labels:[], boxes:[], parents:[], highlight:'', handler:''};
  const cy = cytoscape({container:document.querySelector('#cyto_trace')});
  function pump() {
    if (!port || inFlight || disposed || !queue.length) return;
    inFlight = true;
    port.postMessage({type:'event',payload:queue.shift()});
  }
  cy.on('click','node',event => {
    if (disposed || event.target.hasClass('box')) return;
    const decoder = JSON.parse(state.handler), handle = decoder.handle;
    if (decoder.name !== 'targetValue') throw new Error('The prototype requires targetValue.');
    const payload = {id:handle.id};
    if (handle.maps) payload.maps = handle.maps.join(';');
    payload.type = 'string'; payload.value = event.target.id();
    // Salix.send captures a complete message. It has no stale DOM handler.
    queue.push(payload); pump();
  });
  function render(relayout) {
    const ncls = {}, seen = {}, col = {}, lane = {}, lbl = {}, par = {};
    const graph = {elements:[]};
    for (const [node,cls] of state.nodeclasses) (ncls[node] ||= []).push(cls);
    for (const [node,x,y] of state.positions) {col[node]=x;lane[node]=y;}
    for (const [node,label] of state.labels) lbl[node]=label;
    for (const [node,parent] of state.parents) par[node]=parent;
    for (const [id,label,parent] of state.boxes) {
      seen[id]=true; const data={id,label}; if(parent)data.parent=parent;
      graph.elements.push({data,classes:'box'});
    }
    function node(id) {
      if(seen[id])return;seen[id]=true;
      const data={id,label:id in lbl?lbl[id]:id};
      if(id in col){data.col=col[id];data.lane=lane[id];}
      if(id in par)data.parent=par[id];
      graph.elements.push({data,classes:(ncls[id]||[]).join(' ')});
    }
    state.nodes.forEach(node);
    for(const [a,label,b] of state.graph){node(a);node(b);graph.elements.push({data:{id:'e'+a+'_'+b,source:a,target:b,label}});}
    graph.style=state.cystyle.map(style=>({selector:style.selector,style:style.style}));
    cy.json(graph);cy.nodes().removeClass('current');
    if(state.highlight)cy.getElementById(state.highlight).addClass('current');
    cy.maxZoom(2);
    cy.layout({name:'preset',positions:n=>({x:(n.data('col')||0)*80,y:(n.data('lane')||0)*60}),fit:relayout,padding:24,animate:false}).run();
  }
  function patchExtra(edits) {
    let relayout=false;
    for(const edit of edits){
      if(edit.type!=='setExtra')throw new Error('The prototype accepts only widget extra edits.');
      if(!Object.hasOwn(state,edit.name))throw new Error('The widget field is unknown.');
      state[edit.name]=edit.extra;
      if(['graph','nodes','positions','boxes','parents'].includes(edit.name))relayout=true;
    }
    render(relayout);
  }
  const extra=[];
  function apply(dom,patch){
    if(dom===alien){extra.push(...(patch.edits||[]));return;}
    for(const edit of patch.edits||[]){
      if(edit.type==='setProp')dom[edit.name]=edit.val;
      else if(edit.type==='setEvent')continue;
      else throw new Error('The recorded initialization edit is not supported by the prototype.');
    }
    for(const child of patch.patches||[])apply(dom.childNodes[child.pos],child);
  }
  apply(document.body,initial.patch);patchExtra(extra);
  window.probe={cy,patchExtra,state,dispose(){disposed=true;queue.length=0;cy.destroy();port?.close();},get inFlight(){return inFlight;}};
  window.addEventListener('message',function connect(event){
    if(port||event.source!==parent||event.data?.nonce!==nonce||event.ports.length!==1)return;
    window.removeEventListener('message',connect);port=event.ports[0];
    port.onmessage=()=>{inFlight=false;pump();};port.postMessage({type:'connected'});pump();
  });
  parent.postMessage({type:'prototype-ready',nonce},'*');
}
