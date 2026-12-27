module Position

value field(rel[int a, int b] r) = r<c>;

// The error has the position of the relation in `field`.
void main() {
  field({<1, 2>});
}
