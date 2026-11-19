module spacetime::eval::QLInputs

// Inputs and edit of PerfQL.

import spacetime::lib::holes::Hole;
import spacetime::demo::ql::QL;
import spacetime::demo::ql::Base;

import List;
import String;

@synopsis{The questions the user can answer (not the computed ones), in a fixed order.}
list[str] answerable(start[Form] f) = sort([ "<q.name>" | /Question q := f, q is answerable ]);

@synopsis{An answer to a random question, with a valid value for its type.}
Msg qlAnswer(list[str] qs, Schema schema, int r) {
  str q = qs[r % size(qs)];
  str v = "";
  switch (schema[q]) {
    case vint():  v = "<(r / 7) % 100>";
    case vbool(): v = (r / 7) % 2 == 0 ? "true" : "false";
    default:      v = "s<(r / 7) % 10>";
  }
  return updateQuestion(q, v);
}

@synopsis{The edit: change the type of one question (boolean to string, the case of QL's own migrateMsg).}
str qlEdit(start[Form] f) {
  str src = "<f>";
  str edited = replaceFirst(src, "hasMaintLoan: boolean", "hasMaintLoan: string");
  if (edited == src) throw "qlEdit: the question hasMaintLoan: boolean is not in the form";
  return edited;
}
