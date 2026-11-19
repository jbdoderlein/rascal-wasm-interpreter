@license{fixture license}
@contributor{fixture contributor}
@synopsis{fixture synopsis}
@exercise{module metadata}
@Flag
@x=missingModuleTagName
module TagsFixture

@doc{type}
public data Tagged = tagged(int n);
@doc{alias}
public alias TaggedInt = int;
@doc{global}
public int global = 7;
@doc{function}
public int visible(TaggedInt n) = n + global;
@doc{private}
private int hidden() = 3;
public bool fixtureCheck() = visible(2) == 9 && tagged(1).n == 1 && hidden() == 3;
