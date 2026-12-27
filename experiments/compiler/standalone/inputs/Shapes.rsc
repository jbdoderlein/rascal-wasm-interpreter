module Shapes
// Data types, patterns, a loop, and a reducer.
import IO;

data Shape
  = circle(int radius)
  | rectangle(int width, int height)
  | group(list[Shape] shapes);

int area(circle(int r)) = 3 * r * r;
int area(rectangle(int w, int h)) = w * h;
int area(group(list[Shape] shapes)) = (0 | it + area(s) | s <- shapes);

str describe(Shape shape) {
  switch (shape) {
    case circle(_): return "circle";
    case rectangle(w, w): return "square";
    case rectangle(_, _): return "rectangle";
    default: return "group";
  }
}

void main() {
  list[Shape] shapes = [];
  for (int i <- [1 .. 5]) {
    if (i mod 2 == 0) {
      shapes += circle(i);
    } else {
      shapes += rectangle(i, 3);
    }
  }
  Shape everything = group(shapes);
  for (Shape s <- shapes) {
    println("<describe(s)> <area(s)>");
  }
  println("total <area(everything)>, <size([s | /Shape s := everything])> shapes");
}
int size(list[Shape] shapes) = (0 | it + 1 | _ <- shapes);
