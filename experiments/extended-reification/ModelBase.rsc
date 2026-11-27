module ModelBase

import ParseTree;

data Model(str version="initial")
  = model()
  | entry(int n, bool enabled=true)
  | entry(str s)
  ;

type[Model] baseType() = #Model;

data Diagram(str name="common")
  = buildDiagram(str name="variant", str derived=name)
  ;
