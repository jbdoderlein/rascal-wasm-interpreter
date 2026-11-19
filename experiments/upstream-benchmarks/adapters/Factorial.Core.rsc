bool benchmark20(int repetitions) {
  for (int _ <- [0..repetitions]) if (fac(20) != 2432902008176640000) return false;
  return true;
}
