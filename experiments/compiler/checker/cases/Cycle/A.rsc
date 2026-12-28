module cycle::A
import cycle::B;
int a() = b();
int wrong = c();
