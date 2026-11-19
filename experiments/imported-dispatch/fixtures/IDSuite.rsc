module IDSuite
import IDBase;
import IDReverse;
import IDExtend;
import IDImport;
import IDA;
import IDB;
import IDXY;
import IDYX;
import IDLocal;
import IDOverExtend;
import IDCtor;
import IDCtorA;

tuple[int,int,int] shapeInitial() = <IDBase::direct(2),IDBase::viaB(2),IDBase::qualified(2)>;
tuple[int,int,int] shapeMutation() = <IDBase::setState(20),IDBase::direct(2),IDBase::viaB(2)>;
tuple[int,int,int] shapeQualified() = <IDA::f(2),IDB::viaB(2),IDBase::qualified(2)>;
tuple[int,int,int] shapeRetained() { int(int) a=IDBase::keepBase(); int(int) b=IDBase::keepB(); int(int) c=IDA::keep(); return <a(2),b(2),c(2)>; }
tuple[int,int,int,int] retainedMutation() { int(int) inherited=IDBase::keepBase(); int(int) imported=IDImport::keepImport(); IDBase::setState(40); IDA::bump(); return <inherited(2),imported(2),IDBase::viaB(2),IDA::f(2)>; }
tuple[int,int,int] reverseShape() = <IDReverse::direct(2),IDReverse::viaB(2),IDReverse::qualified(2)>;
tuple[int,int,int] pureExtend() = <IDExtend::f(2),IDExtend::setState(30),IDExtend::f(2)>;
tuple[int,int] importEnvironment() = <IDImport::viaImport(2),IDImport::helper(2)>;
int xy() = IDXY::collide(2);
int yx() = IDYX::collide(2);
tuple[str,str] distinct() = IDXY::distinct();
tuple[int,int] qualified() = IDXY::qualified();
tuple[value,value] retainedImports() { value(value) a=IDXY::retain(); value(value) b=IDYX::retain(); return <a(2),b(2)>; }
tuple[value,int] importShadow() = IDXY::shadow();
tuple[int,str] localCollision() = <IDLocal::localCall(2),IDLocal::importedAlternative()>;
value retainedLocal() { value(value) a=IDLocal::retain(); return a(2); }
tuple[value,int] localShadow() = IDLocal::shadow();
tuple[int,value,tuple[value,int]] extendedOverload() { value(value) a=IDOverExtend::retain(); return <IDOverExtend::collide(2),a(2),IDOverExtend::shadow()>; }
tuple[str,str,str] xyPatterns() = <IDXY::patterns(0),IDXY::patterns(1),IDXY::patterns(2)>;
tuple[str,str,str] yxPatterns() = <IDYX::patterns(0),IDYX::patterns(1),IDYX::patterns(2)>;
tuple[str,str,str] extendPatterns() = <IDOverExtend::patterns(0),IDOverExtend::patterns(1),IDOverExtend::patterns(2)>;
tuple[str,str] failFallback() = <IDXY::fallback(5),IDOverExtend::fallback(5)>;
int badOverload() = IDXY::wrong();
value ctorValues() = IDCtor::constructors();
value ctorRetained() { node(value) c=IDCtor::retain(); return c(7); }
value badCtor() = IDCtor::wrong();
int narrowOverload() { int(int) a=IDXY::narrow(); return a(2); }
