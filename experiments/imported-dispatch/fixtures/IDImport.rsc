module IDImport
import IDA;
int state = 50;
int helper(int x) = x + 500;
int viaImport(int x) = f(x);
int(int) keepImport() = f;
