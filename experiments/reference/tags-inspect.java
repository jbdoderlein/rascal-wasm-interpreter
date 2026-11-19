import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.Map;
import com.google.gson.*;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.interpreter.result.AbstractFunction;
import org.rascalmpl.interpreter.result.OverloadedFunction;
import org.rascalmpl.uri.URIUtil;
import io.usethesource.vallang.IValue;

// Inspect the stored values for the same acceptance cases.
class TagsInspect {
    public static void main(String[] args) throws Exception {
        Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        if (!origin.toRealPath().equals(Path.of(args[3]).toRealPath())) throw new IllegalStateException("Evaluator origin differs");
        var monitor = new NullRascalMonitor();
        var evaluator = ReferenceProbe.evaluator(args, monitor);
        var vf = evaluator.getValueFactory();
        var results = new ArrayList<Map<String, Object>>();
        for (var item : JsonParser.parseString(Files.readString(Path.of(args[0]))).getAsJsonArray()) {
            var test = item.getAsJsonObject();
            if (!test.has("expectedTagValues")) continue;
            evaluator = ReferenceProbe.evaluator(args, monitor);
            String command = test.get("command").getAsString();
            var loc = URIUtil.correctLocation("test", "", "/repl/" + test.get("name").getAsString());
            evaluator.eval(monitor, command.substring(8, command.indexOf(" return f()")), loc);
            IValue value = evaluator.eval(monitor, "f;", loc).getValue();
            AbstractFunction function = value instanceof OverloadedFunction ? ((OverloadedFunction)value).getPrimaryCandidates().get(0) : (AbstractFunction)value;
            var tags = new LinkedHashMap<String, String>();
            boolean passed = true;
            for (var entry : test.getAsJsonObject("expectedTagValues").entrySet()) {
                var expectedJson = entry.getValue().getAsJsonPrimitive();
                IValue expected = expectedJson.isNumber() ? vf.integer(expectedJson.getAsInt()) : vf.string(expectedJson.getAsString());
                IValue actual = function.getTag(entry.getKey());
                tags.put(entry.getKey(), actual == null ? null : actual.toString());
                passed &= expected.equals(actual);
            }
            passed &= !function.hasTag("notPresent") && function.getTag("notPresent") == null;
            var result = new LinkedHashMap<String,Object>();
            result.put("name", test.get("name").getAsString());
            result.put("tags", tags);
            result.put("passed", passed);
            results.add(result);
            if (!passed) throw new AssertionError(result);
        }
        evaluator = ReferenceProbe.evaluator(args, monitor);
        var loc = URIUtil.correctLocation("test", "", "/repl/tags-identity-redeclaration");
        evaluator.eval(monitor, "@doc{A} int identity(int n)=n;", loc);
        IValue first = evaluator.eval(monitor, "identity;", loc).getValue();
        evaluator.eval(monitor, "@doc{B} int identity(int n)=n;", loc);
        IValue differentTag = evaluator.eval(monitor, "identity;", loc).getValue();
        evaluator.eval(monitor, "@doc{A} int identity(int n)=n;", loc);
        IValue sameTag = evaluator.eval(monitor, "identity;", loc).getValue();
        var identity = new LinkedHashMap<String,Object>();
        identity.put("name", "tags-identity-redeclaration");
        identity.put("valueClass", first.getClass().getName());
        identity.put("differentTagEquals", first.equals(differentTag));
        identity.put("sameTagEquals", first.equals(sameTag));
        identity.put("sameTagSameObject", first == sameTag);
        identity.put("differentTagListEquals", vf.list(first).equals(vf.list(differentTag)));
        identity.put("sameTagListEquals", vf.list(first).equals(vf.list(sameTag)));
        var writer = vf.mapWriter();
        writer.put(first, vf.integer(1));
        var map = writer.done();
        identity.put("differentTagMapKey", map.containsKey(differentTag));
        identity.put("sameTagMapKey", map.containsKey(sameTag));
        identity.put("differentTagValueClass", differentTag.getClass().getName());
        identity.put("sameTagValueClass", sameTag.getClass().getName());
        identity.put("differentTagCandidateCount", ((OverloadedFunction)differentTag).getPrimaryCandidates().size());
        identity.put("sameTagCandidateCount", ((OverloadedFunction)sameTag).getPrimaryCandidates().size());
        boolean identityPassed = !first.equals(differentTag) && !first.equals(sameTag) && first != sameTag
            && !vf.list(first).equals(vf.list(differentTag)) && !vf.list(first).equals(vf.list(sameTag))
            && !map.containsKey(differentTag) && !map.containsKey(sameTag);
        identity.put("passed", identityPassed);
        if (!identityPassed) throw new AssertionError(identity);
        results.add(identity);
        Files.writeString(Path.of(args[2]), new GsonBuilder().setPrettyPrinting().create().toJson(results) + "\n");
    }
}
