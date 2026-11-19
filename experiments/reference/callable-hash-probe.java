import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import com.google.gson.GsonBuilder;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.uri.URIUtil;

// Use the existing harness factory. Do not compile or change the reference.
class CallableHashProbe {
    public static void main(String[] args) throws Exception {
        Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        if (!origin.toRealPath().equals(Path.of(args[3]).toRealPath())) {
            throw new IllegalStateException("Evaluator origin differs from the pinned source build");
        }
        var monitor = new NullRascalMonitor();
        var evaluator = ReferenceProbe.evaluator(args, monitor);
        var loc = URIUtil.correctLocation("test", "", "/callable-hash");
        evaluator.eval(monitor, "int f(int n)=1;", loc);
        evaluator.eval(monitor, "int g(int n)=2;", loc);
        var a = evaluator.eval(monitor, "(f+g);", loc).getValue();
        var b = evaluator.eval(monitor, "(g+f);", loc).getValue();
        var c = evaluator.eval(monitor, "(f+g);", loc).getValue();
        var factory = evaluator.getValueFactory();
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("class", a.getClass().getName());
        result.put("hashDeclaringClass", a.getClass().getMethod("hashCode").getDeclaringClass().getName());
        result.put("reversedJavaEquals", a.equals(b));
        result.put("sameOrderJavaEquals", a.equals(c));
        result.put("reversedHashEqual", a.hashCode() == b.hashCode());
        result.put("sameOrderHashEqual", a.hashCode() == c.hashCode());
        result.put("hashMatchesObjectIdentity", a.hashCode() == System.identityHashCode(a));
        result.put("reversedListContains", factory.list(a).contains(b));
        result.put("reversedListEquals", factory.list(a).equals(factory.list(b)));
        result.put("sameOrderListEquals", factory.list(a).equals(factory.list(c)));
        result.put("aliasListEquals", factory.list(a).equals(factory.list(a)));
        result.put("reversedSetContains", factory.set(a).contains(b));
        var writer = factory.mapWriter();
        writer.put(a, factory.integer(1));
        var map = writer.done();
        result.put("reversedMapContainsKey", map.containsKey(b));
        result.put("aliasMapContainsKey", map.containsKey(a));
        result.put("scope", "One JVM process. Identity hash collisions are possible in other processes.");
        System.out.println(new GsonBuilder().setPrettyPrinting().create().toJson(result));
    }
}
