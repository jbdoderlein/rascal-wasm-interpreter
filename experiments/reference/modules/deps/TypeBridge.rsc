module deps::TypeBridge
import deps::TypeLeaf;
bool bridgeUsesTypes() { LeafAlias n = 1; LeafADT v = makeLeaf(); return n == 1 && v is leafValue; }
