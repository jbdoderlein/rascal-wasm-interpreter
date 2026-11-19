module RegexRoutes

data Request = get(str path);

tuple[str,str] resource(Request request) {
  if (get(/^\/salix\/<rest:.*?>\.<ext:[^.]*>$/) := request) return <rest,ext>;
  return <"","">;
}

tuple[str,str] extension(Request request) {
  if (get(path:/\.<ext:[^.]*>$/) := request) return <path,ext>;
  return <"","">;
}

str() capture() {
  if (/<word:[a-z]+>/ := "retained") return str(){return word;};
  return str(){return "miss";};
}

str() held = str(){return "unset";};
void remember(){held=capture();return;}
str retainedValue()=held();
