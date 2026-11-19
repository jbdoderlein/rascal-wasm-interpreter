ColoredTree benchmarkTree(int depth,int seed) {
  if (depth==0) return leaf(seed);
  ColoredTree l=benchmarkTree(depth-1,seed*2),r=benchmarkTree(depth-1,seed*2+1);
  if (depth%3==0) return red(l,r);
  if (depth%3==1) return green(l,r);
  return black(l,r);
}
ColoredTree benchmarkInput6=benchmarkTree(6,1);
ColoredTree benchmarkInput8=benchmarkTree(8,1);
bool benchmarkCount6(int repetitions) {
  for (int _ <- [0..repetitions]) if (countAll(benchmarkInput6) != <9,18,36>) return false;
  return true;
}
bool benchmarkBlack8(int repetitions) {
  for (int _ <- [0..repetitions]) if (countAll(allBlack(benchmarkInput8)) != <0,255,0>) return false;
  return countAll(benchmarkInput8)==<36,73,146>;
}
bool benchmarkSwap8(int repetitions) {
  for (int _ <- [0..repetitions]) if (swapAll(swapAll(benchmarkInput8)) != benchmarkInput8) return false;
  return true;
}
