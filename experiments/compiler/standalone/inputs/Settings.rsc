module Settings

str name = "settings";
int step = 3;

int choose(1) = 10;
default int choose(int n) = n;

str options(bool verbose = false, str prefix = name + (verbose ? "!" : "?")) = prefix;
