module IDCtor
import IDCtorA;
import IDCtorB;
tuple[LeftToken,RightToken] constructors() = <token(2),token("a")>;
node(value) retain() = token;
LeftToken wrong() = token(true);
