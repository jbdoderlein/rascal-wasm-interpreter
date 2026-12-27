module cycle::B
import cycle::C;
int b() = c();
