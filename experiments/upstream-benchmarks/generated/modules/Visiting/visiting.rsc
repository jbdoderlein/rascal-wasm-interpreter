module Visiting::visiting


data ColoredTree =
     leaf(int n)
     | red(ColoredTree left, ColoredTree right)
     | black(ColoredTree left, ColoredTree right)
     | green(ColoredTree left, ColoredTree right)
     ;

public tuple[int, int, int] countAll(ColoredTree t){
   cntRed = 0; cntBlack =0; cntGreen = 0;
   visit(t){
     case red(l,r) : cntRed += 1;
     case black(l,r) : cntBlack += 1;
     case green(l,r) : cntGreen += 1;   
   }
   return <cntRed, cntBlack, cntGreen>;
}

public ColoredTree allBlack(ColoredTree t){
   return 
   visit(t){
     case red(l,r) => black(l,r)
     case green(l,r) => black(l,r)
   };
}

public ColoredTree swapAll(ColoredTree t){
   return 
   visit(t){
     case red(l,r) => red(r,l)
     case black(l,r) => black(r,l)
     case green(l,r) => green(r,l)
   };
}

