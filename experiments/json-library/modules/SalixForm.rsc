// Core excerpts: Copyright (c) 2017, Tijs van der Storm (CWI).
// License: BSD-2-Clause. See LICENSE.salix in the fixture directory.
module SalixForm
import lang::json::IO;
import Type;
data Msg = submitted(map[str,value] fields) | wrapped(Msg inner);
data Handle = handle(int id, list[int] maps=[]);
alias Encoding = tuple[int id, map[int,value] from, map[value,int] to, map[int,value] closures];
Encoding state=<0,(),(),()>;
private &U _decode(int funcId, type[&U] _) = d
  when
    &U d := state.from[funcId];
    
private default &U _decode(int funcId, type[&U] t) { 
  throw "No corresponding function found with <funcId> and type <t>\n(<state>)"; 
}


&T decode(Handle h, type[&T] t) = decode(h.id, t); 

&T decode(int funcId, type[&T] t) = _decode(funcId, t); 


Msg parseMsg("formData", Handle h, map[str, value] p)
  = applyMaps(h, decode(h, t)(parseJSON(#map[str,value], pl)))
  when 
    type[Msg(map[str,value])] t := #Msg(map[str,value]),
    str pl := p["payload"]; // work-around on dispatch bug with java functions

Msg applyMaps(Handle h, Msg msg) = ( msg | decode(m, #(Msg(Msg)))(it) | int m <- h.maps );




bool checkFormEvent() {
  state.from[1]=submitted;
  state.from[2]=wrapped;
  map[str,value] fields=("name":"Ada","count":3,"checked":true);
  return parseMsg("formData",handle(1,maps=[2]),("payload":asJSON(fields)))
    == wrapped(submitted(fields));
}
