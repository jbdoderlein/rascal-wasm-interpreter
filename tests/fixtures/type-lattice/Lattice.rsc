module Lattice

import Type;
import List;

data D = d();
data E = e(int n);
data P[&T] = p(&T x);

list[type[value]] lattice = [
  #void, #value, #int, #real, #rat, #num, #bool, #str, #loc, #datetime, #node,
  #list[int], #list[num], #list[value], #list[void], #set[int], #set[real],
  #map[str,int], #map[str,num], #map[value,void],
  #tuple[int,value], #tuple[value,int], #tuple[int,str], #tuple[int], #tuple[int a, str b],
  #tuple[num a, value b], #tuple[void],
  #rel[int,str], #lrel[int,str],
  #int(int), #int(str), #num(int), #value(int,int), #void(int),
  #D, #E, #P[int], #P[num], #P[str]
];

// One entry per ordered pair: indexes, lub, glb, and the three Boolean relations.
lrel[int, int, Symbol, Symbol, bool, bool, bool] latticeTable()
  = [ <i, j, lub(a.symbol, b.symbol), glb(a.symbol, b.symbol),
       comparable(a, b), equivalent(a, b), intersects(a, b)>
    | i <- [0..size(lattice)], j <- [0..size(lattice)],
      type[value] a := lattice[i], type[value] b := lattice[j] ];
