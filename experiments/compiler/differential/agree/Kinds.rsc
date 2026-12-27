module Kinds
import IO;
import List;
import Type;
data E = lit(int n) | add(E l, E r) | neg(E e);
value k1(value v) { if ((1: int x) := v) return x; return 0; }
value k2(value v) { switch (v) { case (1: x): return x; case int y: return y; } return 0; }
value k3(str s) { if (/^<a:[a-z]+>-<b:[0-9]+>$/ := s) return <a, b>; return s; }
value k4(str s) = [ w | /<w:\w+>/ := s ];
value k5(str s, str p) = /x<p>y/ := s;
value k6(str s) { p = "b"; if (/<a:[a-z]><p>/ := s) return a; return ""; }
value k7(str s) { switch (s) { case /^a<r:.*>$/: return r; case /b/: return "b"; default: return "?"; } }
value k8(str s) = visit (s) { case /<x:[aeiou]>/ => "<x><x>" };
value k9(str s) { int n = 0; for (/<w:[a-z]+>/ := s) { n += 1; if (w == "stop") break; } return n; }
value k10(str s) { x = "k"; for (/<x:[a-z]>/ := s) println(x); return x; }
value k11(str s) = /(?i)HEL<rest:[a-z]*>/ := s ? rest : "no";
value k12(str s) = /\<<x:[a-z]*>\>/ := s ? x : "no";
value k13(str s) = !(/<x:q>/ := s) && /<x:h>/ := s;
value k14(list[value] l) = [ v | /<v:a+>/ <- l ];
value k15(E e) { if (!lit(int n) := e) return 1; return 0; }
value k16(list[E] l) = [ x | x:!lit(_) <- l ];
value k17(value v) { if ([!3, x] := v) return x; return 0; }
value k18(value v) { if (![int x, int y] := v) return "no"; return x; }
value k19(value v) = type[int] t := v;
value k20(value v) { if (type(\int(), _) := v) return "int"; return "other"; }
value k21(type[value] t) { switch (t) { case type(\list(s), _): return s; case type(s, _): return s; } return 0; }
value k22(int n) = 99999999999999999999 + n;
bool k23(int n) = n == 123456789012345678901234567890;
value k24(value v) { if (99999999999999999999 := v) return "big"; return "small"; }
value k25(list[int] l) = l << 3;
value k26(list[int] l) = 3 >> l;
type[value] k27(&T x, type[&T] t) = #&T;
type[value] k28(&T x) = #list[&T];
type[value] k29(list[&T] x) = #map[&T, &T <: int];
value k30(str n) { switch ("abc") { case "a<n>": return 1; default: return 2; } }
value k31(E e, str n) = visit (e) { case "a<n>" => "b" };
value k32(str n) = "a<n>" := "abc";
value k33(str n) { m = "bc"; r = "a<m><n>" := "abcd"; return r; }
// > k1((1:2));
// > k1(3);
// > k2(5);
// > k2((1:2));
// > k3("ab-12");
// > k3("12");
// > k4("ab cd ef");
// > k5("axqyb", "q");
// > k5("axqyb", "r");
// > k6("abc");
// > k7("axyz");
// > k7("cbc");
// > k7("ccc");
// > k8("hello world");
// > k9("a b stop c d");
// > k10("ab");
// > k11("hello");
// > k12("a<bcd>e");
// > k13("hello");
// > k15(lit(1));
// > k15(neg(lit(1)));
// > k16([lit(1), neg(lit(2))]);
// > k17([1,2]);
// > k17([3,2]);
// > k18([1,2]);
// > k18([1]);
// > k19(#int);
// > k19(1);
// > k20(#int);
// > k20(#str);
// > k21(#list[int]);
// > k21(#str);
// > k22(1);
// > k23(1);
// > k24(99999999999999999999);
// > k24(9);
// > k25([1]);
// > k26([1]);
// > k27(1, #int);
// > k28(1);
// > k29(["a"]);
// > k30("bc");
// > k31(lit(1), "bc");
// > k32("bc");
// > k32("b");
// > k33("d");
