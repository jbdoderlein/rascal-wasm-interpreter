// Example grammars and programs for the grammar playground.
export const examples = [
  {
    name: 'State machine',
    grammar: String.raw`module StateMachine

layout Standard = WhitespaceOrComment* !>> [\ \t\n\r] !>> "//";
// The @category tag sets the color of the program text.
lexical WhitespaceOrComment = [\ \t\n\r] | @category="comment" "//" ![\n]* $;

keyword Reserved = "statemachine" | "events" | "initial" | "state" | "end";
lexical Id = ([a-zA-Z_] [a-zA-Z0-9_]* !>> [a-zA-Z0-9_]) \ Reserved;

start syntax Machine
  = machine: "statemachine" Id name
             "events" {Id ","}+ events
             "initial" Id initial
             State* states
  ;

syntax State = state: "state" Id name Transition* transitions "end";

syntax Transition = transition: Id event "=\>" Id target;
`,
    program: `statemachine TrafficLight

// Events that the machine accepts.
events next, reset

initial red

state red
  next => green
end

state green
  next => yellow
  reset => red
end

state yellow
  next => red
end
`,
  },
  {
    name: 'Expressions',
    grammar: String.raw`module Expressions

layout Whitespace = [\ \t\n\r]* !>> [\ \t\n\r];

lexical Number = @category="number" [0-9]+ !>> [0-9];
lexical Name = [a-z][a-z0-9]* !>> [a-z0-9];

start syntax Program = Statement* statements;

syntax Statement = assign: Name name "=" Expression val ";";

// Each ">" level binds weaker than the level before it.
syntax Expression
  = number: Number
  | variable: Name
  | bracket "(" Expression ")"
  > left ( multiply: Expression lhs "*" Expression rhs
         | divide: Expression lhs "/" Expression rhs
         )
  > left ( add: Expression lhs "+" Expression rhs
         | subtract: Expression lhs "-" Expression rhs
         )
  ;
`,
    program: `x = 1 + 2 * 3;
y = (x - 4) / 2 - 1;
`,
  },
  {
    name: 'Entities',
    grammar: String.raw`module Entities

layout Standard = WhitespaceOrComment* !>> [\ \t\n\r] !>> "//";
// The @category tag sets the color of the program text.
lexical WhitespaceOrComment = [\ \t\n\r] | @category="comment" "//" ![\n]* $;

keyword Reserved = "entity" | "extends" | "datatype" | "many";
lexical Id = ([a-zA-Z_] [a-zA-Z0-9_]* !>> [a-zA-Z0-9_]) \ Reserved;

start syntax Domain = Definition* definitions;

syntax Definition
  = datatype: "datatype" Id name
  | entity: "entity" Id name Extends? parent "{" Feature* features "}"
  ;

syntax Extends = "extends" Id superType;

syntax Feature = feature: "many"? many Id name ":" Id featureType;
`,
    program: `datatype String
datatype Date

// A small blog model.
entity Post {
  title: String
  published: Date
  many comments: Comment
}

entity Comment extends Post {
  author: String
}
`,
  },
];
