module GapReader

// Reads a value of a type that this module does not import, as salix::util::SaveLoad does.
import ValueIO;

&T glReadBack(type[&T] t, str text) = readTextValueString(t, text);
