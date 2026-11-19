@examples{Locations identify resources. Constructing |browser:///notes/test.rsc| does not open a file.}
module LocationSources

loc echo(loc input)=input;
str classifyLocation(loc _)="location";
str classifyLocation(str _)="string";
public loc sourceRoot=|browser:///notes/test.rsc|;

// This body follows the user's complete LanguageExercise location case.
bool exerciseLocations() {
  str scheme = "memory", part = "example";
  loc base = |<scheme>:///<part>/file.rsc|;
  loc region = base(3, 4, <1, 3>, <1, 7>);
  return base.scheme == "memory" && base.path == "/example/file.rsc"
    && region.offset == 3 && region.length == 4
    && region.begin == <1, 3> && region.end == <1, 7>
    && base[path="/other"].path == "/other";
}
bool browserIdentity() = sourceRoot.scheme=="browser"
  && sourceRoot.path=="/notes/test.rsc"
  && echo(sourceRoot)==sourceRoot
  && classifyLocation(sourceRoot)=="location"
  && classifyLocation("text")=="string";
