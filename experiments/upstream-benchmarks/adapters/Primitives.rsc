module benchmarks::Primitives
import List;
import analysis::graphs::Graph;
list[int] benchmarkDescending1000=[1000..0];
list[int] benchmarkExpected1000=[1..1001];
list[int] benchmarkDescending4000=[4000..0];
list[int] benchmarkExpected4000=[1..4001];
list[int] benchmarkOrdered4000=[1..4001];
list[int] benchmarkDuplicate4000=[i%31 | i <- [4000..0]];
list[int] benchmarkExpectedDuplicate4000=[i | i <- [0..31], _ <- [x | x <- benchmarkDuplicate4000, x==i]];
rel[int,int] benchmarkChain100={<i,i+1> | i <- [0..100]};
rel[int,int] benchmarkChain500={<i,i+1> | i <- [0..500]};
rel[int,int] benchmarkChain2000={<i,i+1> | i <- [0..2000]};
list[int] benchmarkPath100=[0..101];
list[int] benchmarkPath500=[0..501];
list[int] benchmarkPath2000=[0..2001];
bool benchmarkSort1000(int repetitions) {
  for (_ <- [0..repetitions]) if (sort(benchmarkDescending1000) != benchmarkExpected1000) return false;
  return true;
}
bool benchmarkSort4000(int repetitions) {
  for (_ <- [0..repetitions]) if (sort(benchmarkDescending4000) != benchmarkExpected4000) return false;
  return true;
}
bool benchmarkSortOrdered4000(int repetitions) {
  for (_ <- [0..repetitions]) if (sort(benchmarkOrdered4000) != benchmarkExpected4000) return false;
  return true;
}
bool benchmarkSortDuplicate4000(int repetitions) {
  for (_ <- [0..repetitions]) if (sort(benchmarkDuplicate4000) != benchmarkExpectedDuplicate4000) return false;
  return true;
}
bool benchmarkGraph100(int repetitions) {
  for (_ <- [0..repetitions]) if (shortestPathPair(benchmarkChain100,0,100) != benchmarkPath100) return false;
  return true;
}
bool benchmarkGraph500(int repetitions) {
  for (_ <- [0..repetitions]) if (shortestPathPair(benchmarkChain500,0,500) != benchmarkPath500) return false;
  return true;
}
bool benchmarkGraph2000(int repetitions) {
  for (_ <- [0..repetitions]) if (shortestPathPair(benchmarkChain2000,0,2000) != benchmarkPath2000) return false;
  return true;
}
