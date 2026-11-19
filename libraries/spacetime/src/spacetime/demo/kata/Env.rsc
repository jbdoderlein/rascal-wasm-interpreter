module spacetime::demo::kata::Env

extend spacetime::demo::kata::App;

import spacetime::meta::ControlMeta;
import spacetime::demo::kata::Check;


// Migration of the new types

// Nullable
// Note : this is partially harmfull
// because if a class is removed then readd we lose it (but ok this is lossy transformation)
// but other wise it respect the identity rule
value migrate(vNullableBoundedStrRef(set[str] _), vNullableBoundedStrRef(set[str] _), to:nothing()) = to;
value migrate(vNullableBoundedStrRef(set[str] _), vNullableBoundedStrRef(set[str] csNew), to:just(str something)) = to when something in csNew;
value migrate(vNullableBoundedStrRef(set[str] _), vNullableBoundedStrRef(set[str] csNew), to:just(str something)) = nothing() when something notin csNew;

// vClassRef
value migrate(vClassRef(_), vClassRef(set[str] acc), Maybe[ObjRef] r) = keepRef(acc, r);

// vClassMulti
value migrate(vClassMulti(_), vClassMulti(set[str] acc), set[ObjRef] rs) = keepRefs(acc, rs);

// Ref <-> multi: keep what the new type accepts, then wrap / take one
value migrate(vClassRef(_), vClassMulti(set[str] acc), Maybe[ObjRef] r) = {k | just(ObjRef k) := keepRef(acc, r)};

value migrate(vClassMulti(_), vClassRef(set[str] acc), set[ObjRef] rs) {
    set[ObjRef] kept = keepRefs(acc, rs);
    return isEmpty(kept) ? nothing() : just(getFirstFrom(kept));
}

value migrate(vClassRef(_), vstr(), nothing()) = "";
value migrate(vClassRef(_), vstr(), just(ObjRef obr)) = obr.class;


// Model and message migration

Maybe[Obj] migrateObj(MyLang k, Obj oldOb){
    try{
        oldOb.fields = migrateRecord(oldOb.fields, schemaOf(emptyObject(k, oldOb.class, oldOb.id).fields));
        return just(oldOb);
    }
    catch: return nothing(); // Maybe good way to express symetrical lense with delete but go simple now
}

Model myMigrate(MyLang oldK, MyLang newK, Model oldM){
    Model newM = init(newK);
    newM.heap = (
        id : newOb | id <- oldM.heap, just(newOb) := migrateObj(newK, oldM.heap[id] )
    );
    newM.currentClass = migrate(oldM.currentClass, newM.currentClass);

    return evalComputedField(newM, newK);
}

bool typeCheck(MyLang k){
    return size(checkKata(k))==0;
}

list[Msg] migrateMsg(MyLang oldK, MyLang newK, Model oldM, Model newM,
        m:changeCurrentClass(Hole class)) = [
            changeCurrentClass(migrate(class, newM.currentClass))];

list[Msg] migrateMsg(MyLang oldK, MyLang newK, Model oldM, Model newM,
        m:deleteObject(loc ref)) = (ref in newM.heap) ? [m] : [];

// here renaming would be fun to handle
list[Msg] migrateMsg(MyLang oldK, MyLang newK, Model oldM, Model newM,
        m:newObject(loc uuid, str cl)) = (cl in newM.schema) ? [m] : [];

list[Msg] migrateMsg(MyLang oldK, MyLang newK, Model oldM, Model newM,
        editField(loc ref, str field, Hole val)){
            if(ref in newM.heap && field in newM.schema[newM.heap[ref].class]){
                return [editField(ref, field, migrate(val, newM.heap[ref].fields[field].typ))];
            }
            return [];
}


// public for meta experiment
public DSLContract[Model,MyLang] spaceTimeContract = dslcontract(
  #MyLang,
  #Model,
  init,
  update,
  view,
  migrateModel = myMigrate,
  migrateMsg = migrateMsg,
  typeCheck = typeCheck
);

App[STModel[Model,MyLang]] KataSpaceTime()
  = spacetime("Kata", example(), spaceTimeContract, staticRoot,
              addCss = [kataCss],
              imageDir = demos + "kata/images/");

App[STModel[STModel[Model,MyLang],start[Control]]] KataSpaceTime2()
  = spacetime2("Kata2", example(), spaceTimeContract, staticRoot);
