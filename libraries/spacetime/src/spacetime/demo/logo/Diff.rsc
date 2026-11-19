module spacetime::demo::logo::Diff

import spacetime::demo::logo::Logo;
import List;
import String;
import ParseTree;


map[str,int] promotedLiterals(start[Logo] oldL, start[Logo] newL)
  = promotedStmts([s | s <- oldL.top.stats], [s | s <- newL.top.stats]);

map[str,int] promotedStmts(list[Stmt] olds, list[Stmt] news){
  map[str,int] res = ();
  for(<Stmt a, Stmt b> <- align(olds, news)){
    res += promotedStmt(a, b);
  }
  return res;
}

map[str,int] promotedStmt((Stmt)`forward <Expr a>`, (Stmt)`forward <Expr b>`) = promotedExpr(a, b);
map[str,int] promotedStmt((Stmt)`turn <Expr a>`, (Stmt)`turn <Expr b>`) = promotedExpr(a, b);
map[str,int] promotedStmt((Stmt)`repeat <Expr a> { <Stmt* ab> }`, (Stmt)`repeat <Expr b> { <Stmt* bb> }`)
  = promotedExpr(a, b) + promotedStmts([s | s <- ab], [s | s <- bb]);
default map[str,int] promotedStmt(Stmt _, Stmt _) = ();

map[str,int] promotedExpr((Expr)`<Int i>`, (Expr)`<Name x> ( <Int _> , <Int _> )`) = ("<x>" : toInt("<i>"));
default map[str,int] promotedExpr(Expr _, Expr _) = ();

str kind((Stmt)`forward <Expr _>`) = "forward";
str kind((Stmt)`turn <Expr _>`) = "turn";
str kind((Stmt)`repeat <Expr _> { <Stmt* _> }`) = "repeat";

@synopsis{How well two statements match: 2 if identical, 1 if same kind, 0 otherwise.}
int score(Stmt a, Stmt b) = ("<a>" == "<b>") ? 2 : ((kind(a) == kind(b)) ? 1 : 0);

@synopsis{Pairs of statements matched by a weighted longest common subsequence.}
@description{
  Identical statements weigh more than statements of the same kind, so unchanged
  statements anchor the alignment and edited ones fill the gaps between them.
}
lrel[Stmt,Stmt] align(list[Stmt] xs, list[Stmt] ys){
  int n = size(xs);
  int m = size(ys);
  // best[<i,j>]: best score aligning xs[i..] with ys[j..]
  map[tuple[int,int],int] best = ();
  for(int i <- [n, n-1 .. -1], int j <- [m, m-1 .. -1]){
    if(i == n || j == m){
      best[<i,j>] = 0;
    } else {
      int s = score(xs[i], ys[j]);
      best[<i,j>] = max([best[<i+1,j>], best[<i,j+1>], s > 0 ? s + best[<i+1,j+1>] : 0]);
    }
  }

  lrel[Stmt,Stmt] res = [];
  int x = 0;
  int y = 0;
  while(x < n && y < m){
    int s = score(xs[x], ys[y]);
    if(s > 0 && best[<x,y>] == s + best[<x+1,y+1>]){
      res += [<xs[x], ys[y]>];
      x += 1;
      y += 1;
    } else if(best[<x,y>] == best[<x+1,y>]){
      x += 1;
    } else {
      y += 1;
    }
  }
  return res;
}

int clamp(int x, tuple[int lo, int hi] bounds)
  = x < bounds.lo ? bounds.lo : (x > bounds.hi ? bounds.hi : x);

test bool repeatPromoted()
  = promotedLiterals(parse(#start[Logo], "repeat 4 { forward size(0,90) turn angle(0,90) }"),
                     parse(#start[Logo], "repeat n(3,12) { forward size(0,30) turn angle(0,90) }"))
    == ("n" : 4);

test bool nestedPromotedDespiteInsertion()
  = promotedLiterals(parse(#start[Logo], "forward 10 repeat 4 { turn 90 forward 20 }"),
                     parse(#start[Logo], "turn 45 forward 10 repeat 4 { turn 90 forward d(0,50) }"))
    == ("d" : 20);

test bool sliderToSliderNotPromoted()
  = promotedLiterals(parse(#start[Logo], "forward a(0,10)"),
                     parse(#start[Logo], "forward b(0,10)"))
    == ();