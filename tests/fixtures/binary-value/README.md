# JVM binary value fixtures

Vallang 1.1.1 wrote this tuple with `IValueOutputStream` and compression
settings `None` and `Normal`. Java's `GZIPOutputStream` wrapped the same
uncompressed wire payload for the gzip case.

```rascal
<-17,123456789012345678901,"π😀",[true,1.25],|memory:///Example.rsc|(7,4,<2,1>,<2,5>)>
```
