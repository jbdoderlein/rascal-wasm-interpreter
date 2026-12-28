module ParamDefaults
// Keyword defaults of a constructor with type parameters.
import Type;
data Box[&T] = box(&T x, list[&T] xs = [], int n = 3, map[str, &T] m = ());
data Pair[&A, &B] = pair(&A a, &B b, set[&B] bs = {}, list[&A] as = []);
public str ints() { b = box(1); l = b.xs; l += [2]; return "<typeOf(b.xs)> <typeOf(l)> <b.n> <typeOf(b.m)>"; }
public str two() { b = box("s"); l = b.xs; l += ["t"]; return "<typeOf(b.xs)> <typeOf(l)> <b.n> <typeOf(b.m)>"; }
public str both() = ints() + " / " + two() + " / " + ints();
public str back() = two() + " / " + ints();
public list[str] kinds() = [kind(box(1).xs), kind(box("a").xs), kind(box(true).xs)];
str kind(list[int] _) = "ints";
default str kind(list[value] _) = "values";
&T first(Box[&T] b, &T other) { list[&T] l = b.xs; l += other; return l[0]; }
public int generic1() = first(box(1), 5);
public str generic2() = first(box("a"), "z");
public value generic3() = <first(box(1), 5), first(box("a"), "z"), first(box(true), false)>;
public value assignInt() { list[int] l = box(1).xs; list[str] s = box("a").xs; l += 1; s += "a"; return <l, s>; }
public value given() = <box("a", xs = ["q"]).m, box(1, xs = [4]).m, box(2, n = 4).xs>;
public value pairs() = <pair(1, "a").bs, pair("a", 1).bs, pair("a", 1).as>;
public str pairTypes() = "<typeOf(pair(1, "a").bs)> <typeOf(pair("a", 1).bs)> <typeOf(pair("a", 1).as)>";
public value loop() { value r = 0; for (int i <- [0..3]) { b = box(i); c = box("<i>"); r = <typeOf(b.xs), typeOf(c.xs), r>; } return r; }
// > ints()
// > two()
// > both()
// > back()
// > kinds()
// > generic1()
// > generic2()
// > generic3()
// > assignInt()
// > given()
// > pairs()
// > pairTypes()
// > loop()
// > both()
// > box(1).xs
// > box("a").xs
