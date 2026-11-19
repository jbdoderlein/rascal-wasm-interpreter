module deps::TypeIsolated
bool isolatedAlias() { UnrelatedAlias s = "x"; return s == "x"; }
bool isolatedQualifiedAlias() { deps::TypeUnrelated::UnrelatedAlias s = "x"; return s == "x"; }
bool isolatedADT() = #UnrelatedADT == #UnrelatedADT;
bool isolatedQualifiedADT() = #deps::TypeUnrelated::UnrelatedADT == #deps::TypeUnrelated::UnrelatedADT;
