module GapWeight

import ParseTree;

data Production(int weight = 0);

type[value] weighted() = type(sort("E"), (sort("E"): prod(sort("E"), [lit("e")], {})[weight = 3]));

int weightOf() = weighted().definitions[sort("E")].weight;

int defaultWeight() = prod(sort("E"), [], {}).weight;
