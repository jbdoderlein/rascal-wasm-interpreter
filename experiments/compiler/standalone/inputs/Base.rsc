module Base

data Shape = circle(int r) | square(int s);

int area(circle(int r)) = 3 * r * r;
default int area(Shape s) = -1;
int twice(int x) = 2 * x;
int scaled(int x, int factor = twice(5)) = x * factor;
int onlyInBase() = 1;
bool started = trace("initialize Base");
bool trace(str text) = true;
