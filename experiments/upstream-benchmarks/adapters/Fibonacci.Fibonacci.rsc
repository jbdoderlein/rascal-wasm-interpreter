bool benchmark15(int repetitions) {
  for (int _ <- [0..repetitions]) if (fib(15) != 610) return false;
  return true;
}
bool benchmark20(int repetitions) {
  for (int _ <- [0..repetitions]) if (fib(20) != 6765) return false;
  return true;
}
