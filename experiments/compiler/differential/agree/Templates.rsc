module Templates
// Control statements in strings.
import IO;
import List;
bool p(str s, bool r) { print(s); return r; }
str t1(int n) = "a<if (n > 1) {>big<} else {>small<}>z";
str t2(int n) = "a<if (n > 1) {>big<}>z";
str t3(list[int] l) = "<for (x <- l) {>[<x>]<}>";
str t4(list[int] l) = "<for (x <- l, x > 1) {><if (x > 2) {><x>,<}><}>";
str t5(int n) { int i = 0; return "<while (i < n) {><i>;<i += 1;}>"; }
str t6(int n) { int i = 0; return "<do {><i>;<i += 1;} while (i < n)>"; }
str t7(list[int] l) = "begin
                      '  <for (x <- l) {>
                      '  item <x>
                      '  <}>
                      'end";
str t8(list[str] l) = "x
                      '    <for (x <- l) {><x>
                      '      more
                      '    <}>";
str t9(value v) = "<if (int x := v) {>int <x><} else {><if (str s := v) {>str <s><} else {>other<}><}>";
str t10(list[int] l) = "<for (x <- l) { y = x * 2;><y> <}>";
str t11(list[int] l) = "<for (x <- l) { int y = x;><y><y += 1; println(y);}>";
str t12(list[int] l) = "<for (x <- l) {><if (x == 2) {>two<}><}><size(l)>";
str t13(list[int] l) { int n = 0; s = "<for (x <- l) { n += x;><n> <}>"; return "<s><n>"; }
str t14(list[int] l) = "<for (x <- l) { if (x == 2) continue;><x><}>";
str t15(list[int] l) = "<for (x <- l) { if (x == 2) break;><x><}>";
str t16(list[int] l) = "<for (x <- l) { if (x == 2) fail;><x><}>";
str t17(list[int] l) { for (x <- l) { s = "<if (x == 2) { return "early";>no<}>"; } return "late"; }
str t18() = "<x := 3><x>";
str t19() = "<if (x := 3) {><x><}>";
str t20() { x = 5; return "<if (int y := x, y > 3) { x = 6;><x><}><x>"; }
str t21() = "<if (p("a", true) || p("b", true), p("c", false)) {>yes<} else {>no<}>";
str t22() = "<for (true || true) {>x<}>";
str t23(list[int] l) = "<while ([int h, *t] := l && h > 0) {><h><l = t;}>";
str t24(list[int] l) = "<while ([int h, *t] := l) {><h><l = t;}>";
str t25(map[str,list[int]] m) = "<for (k <- ["a","b"]) {><k>:
                                '  <for (v <- m[k]) {><v>
                                '  <}>
                                '<}>";
str t26(list[int] l) = "<for (x <- l) {><for (x2 <- l) {><x * x2> <}>
                       '<}>";
str t27() = "<for (x <- [1,2]) {><m()[x]><}>";
map[int,int] m() = (1:1);
list[str] t28(list[int] l) = ["<if (x > 1) {>big<}>" | x <- l];
str t29(list[int] l) { r = for (x <- l) { append "<if (x > 1) {>big<}>"; } return intercalate(",", r); }
list[value] t30(list[int] l) { return for (x <- l) { s = "<if (true) { append x;>a<}>"; append s; } }
str t31() = "<if (1) {>a<}>";
str t32() = "<for (x <- 3) {>a<}>";
// > t1(1);
// > t1(2);
// > t2(1);
// > t2(2);
// > t3([]);
// > t3([1,2]);
// > t4([1,2,3,4]);
// > t5(3);
// > t5(0);
// > t6(3);
// > t6(0);
// > t7([]);
// > t7([1,2]);
// > t8(["a","b\nc"]);
// > t9(1);
// > t9("a");
// > t9([]);
// > t10([1,2]);
// > t11([1,2]);
// > t12([1,2,3]);
// > t13([1,2,3]);
// > t14([1,2,3]);
// > t15([1,2,3]);
// > t16([1,2,3]);
// > t17([1,2,3]);
// > t17([1,3]);
// > t18();
// > t19();
// > t20();
// > t21();
// > t22();
// > t23([1,2,0,3]);
// > t24([1,2]);
// > t25(("a":[1,2],"b":[]));
// > t26([1,2]);
// > t27();
// > t28([1,2]);
// > t29([1,2]);
// > t30([1,2]);
// > t31();
// > t32();
