module cycle::C
import cycle::A;
import List;
int c() = size([a()]);
str s = a();
