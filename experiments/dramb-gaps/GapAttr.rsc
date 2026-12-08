module GapAttr

data GapAttribute = attr(str name, str val);

GapAttribute size(int val) = attr("size", "<val>");

GapAttribute head(str val) = attr("head", val);

GapAttribute \type(str val) = attr("type", val);
