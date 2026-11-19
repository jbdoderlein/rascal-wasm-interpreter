list[int] benchmarkInput32=[0..32];
list[int] benchmarkExpected32=[31..-1];
list[int] benchmarkInput48=[0..48];
list[int] benchmarkExpected48=[47..-1];
bool benchmark32(int repetitions) {
  for (int _ <- [0..repetitions]) if (rev(benchmarkInput32) != benchmarkExpected32) return false;
  return true;
}
bool benchmark48(int repetitions) {
  for (int _ <- [0..repetitions]) if (rev(benchmarkInput48) != benchmarkExpected48) return false;
  return true;
}
