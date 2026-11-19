module spacetime::lib::alignment::EditDistance

import spacetime::core::Trace;
import util::Maybe;
import List;
import Relation;
import Set;
import String;

alias Matrix[&T] = map[int,map[int,&T]];

rel[int,int] dropMaybe(rel[Maybe[int],Maybe[int]] r) = {<x,y> | /<just(x),just(y)> := r};

data Diff[&T]
  = change(&T t1, &T t2, bool equals=false)
  | add(&T t, int pos)
  | remove(&T t, int pos)
  ;

tuple[Matrix[int],Matrix[set[Diff[&T]]]] WFMatrix(list[&T] x, list[&T] y, bool(&T,&T) equals, int(&T,&T) changeCost, int(&T) addCost, int(&T) removeCost) {
    // Cannot use Matrix until rascal PR accepted ...
    map[int,map[int,int]] d = (0:(0:0));
    map[int,map[int,set[Diff[&T]]]] dec = (0:(0:{}));
    int m = size(x);
    int n = size(y);
    // first column: only x is left, so its elements are removed (an add here made
    // `mapping` step to column -1)
    for(i<-[1..m+1]){
        d[i] = (0:d[i-1][0]+removeCost(x[i-1]));
        dec[i] = (0:{remove(x[i-1], i-1)});
    }
    for(j<-[1..n+1]){
        d[0][j] = d[0][j-1]+addCost(y[j-1]);
        dec[0][j] = {add(y[j-1] ,j-1)};
    }
    for(i<-[1..m+1]){
        for(j<-[1..n+1]){
            rel[int, Diff[&T]] costs = {
                <d[i-1][j]+removeCost(x[i-1]), remove(x[i-1], i-1)>,
                <d[i][j-1]+addCost(y[j-1]), add(y[j-1], j-1)>,
                <d[i-1][j-1]+changeCost(x[i-1],y[j-1]), change(x[i-1],y[j-1], equals=equals(x[i-1],y[j-1]))>
            };
            int minimalcost = min(domain(costs));
            d[i][j] = minimalcost;
            dec[i][j] = costs[minimalcost];
        }
    }
    return <d,dec>;
}

rel[Maybe[int],Maybe[int]] mapping(Matrix[set[Diff[&T]]] matrix, int m, int n){
    rel[Maybe[int],Maybe[int]]res = {};
    int i = m;
    int j = n;
    while(i>0 || j>0){
        Diff[&T] d = getOneFrom(matrix[i][j]); // TODO : how to handle multiple path ?
        switch(d){
            case change(_,_): {
                i-=1;
                j-=1;
                res += {<just(i),just(j)>};
            }
            case add(_,_): {
                j-=1;
                res += {<nothing(),just(j)>};
            }
            case remove(_,_): {
                i-=1;
                res += {<just(i),nothing()>};
            }
        }
    }
    return res;
}

test bool levenshtein(){
    str x = "kitten";
    str y = "sitting";
    tuple[Matrix[int],Matrix[set[Diff[int]]]] tdf = WFMatrix(
        chars(x),
        chars(y),
        bool(int i, int j){return i==j;},
        int(int i, int j){return i==j?0:1;},
        int(int _){return 1;},
        int(int _){return 1;}
    );
    return tdf[0][size(x)][size(y)] == 3;
}

alias AlignMethod = rel[int,int](
    Trace[&RTS, &IO, &Code],
    Trace[&RTS, &IO, &Code],
    list[int],
    list[int],
    rel[int, int]
    ,map[&IO, Maybe[list[&IO]]]);


AlignMethod makeAlignFromRTSDistance(bool(&RTS,&RTS) equal, int(&RTS,&RTS) subst, int(&RTS) add, int(&RTS) remove){
    return rel[int,int](
        Trace[&RTS, &IO, &Code] t1, 
        Trace[&RTS, &IO, &Code] t2,
        list[int] oldIds,
        list[int] newIds,
        rel[int, int] _,
        map[&IO, Maybe[list[&IO]]] _){
            tuple[Matrix[int],Matrix[set[Diff[&RTS]]]] wfms = WFMatrix(
                [rtsAt(t1, i) | i<- oldIds],
                [rtsAt(t2, i) | i<- newIds], 
                equal,
                subst,
                add,
                remove
            );
            // mapping pairs positions in the two lists; the VM aligns state ids
            return { <oldIds[i], newIds[j]> | <int i, int j> <- dropMaybe(mapping(wfms[1], size(oldIds), size(newIds))) };
    };
}