module ModelBase

import ParseTree;

data Model(str version="initial")
  = model()
  | entry(int n, bool enabled=true)
  | entry(str s)
  ;

type[Model] baseType() = #Model;
