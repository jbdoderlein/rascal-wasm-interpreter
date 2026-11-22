import java.io.PrintWriter;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import com.google.gson.*;
import io.usethesource.vallang.*;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIUtil;
import org.rascalmpl.values.parsetrees.ITree;
import org.rascalmpl.values.parsetrees.TreeAdapter;

/** Record unordered values in a stable order. Keep ordered children unchanged. */
public class ModuleTreeProbe {
    static final Gson JSON = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();
    static Object canonical(IValue value) {
        if (value instanceof INode) {
            INode node = (INode) value;
            Map<String,Object> result = new TreeMap<>();
            result.put("constructor", node.getName());
            if (node instanceof IConstructor) result.put("datatype", node.getType().getAbstractDataType().getName());
            List<Object> children = new ArrayList<>();
            for (IValue child : node) children.add(canonical(child));
            result.put("children", children);
            if (node.mayHaveKeywordParameters()) {
                Map<String,Object> keywords = new TreeMap<>();
                node.asWithKeywordParameters().getParameters().forEach((key, child) -> keywords.put(key, canonical(child)));
                if (!keywords.isEmpty()) result.put("keywords", keywords);
            }
            return result;
        }
        if (value instanceof IList || value instanceof ISet || value instanceof ITuple) {
            List<Object> children = new ArrayList<>();
            if (value instanceof IList) for (IValue child : (IList) value) children.add(canonical(child));
            if (value instanceof ISet) {
                for (IValue child : (ISet) value) children.add(canonical(child));
                children.sort(Comparator.comparing(JSON::toJson));
            }
            if (value instanceof ITuple) for (IValue child : (ITuple) value) children.add(canonical(child));
            return Map.of(value instanceof ISet ? "set" : value instanceof IList ? "list" : "tuple", children);
        }
        if (value instanceof IMap) {
            List<Object> entries = new ArrayList<>();
            Iterator<Map.Entry<IValue,IValue>> cursor = ((IMap)value).entryIterator();
            while (cursor.hasNext()) {
                var entry = cursor.next();
                entries.add(List.of(canonical(entry.getKey()), canonical(entry.getValue())));
            }
            entries.sort(Comparator.comparing(JSON::toJson));
            return Map.of("map", entries);
        }
        if (value instanceof IString) return Map.of("string", ((IString)value).getValue());
        if (value instanceof IInteger) return Map.of("integer", value.toString());
        if (value instanceof ISourceLocation) return Map.of("location", value.toString());
        if (value instanceof IBool) return Map.of("bool", ((IBool)value).getValue());
        throw new IllegalStateException("Unrecorded value type: " + value.getType());
    }
    public static void main(String[] args) throws Exception {
        Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        if (!origin.toRealPath().equals(Path.of(args[2]).toRealPath())) throw new IllegalStateException("Wrong evaluator: " + origin);
        var monitor = new NullRascalMonitor();
        Evaluator evaluator = ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(), new PrintWriter(System.err,true),new PrintWriter(System.err,true),monitor);
        evaluator.addRascalSearchPath(URIUtil.createFileLocation(Path.of(args[3]).toAbsolutePath()));
        var commandOrigin = URIUtil.correctLocation("test", "", "/module-tree-probe");
        evaluator.eval(monitor, "import ParseTree;", commandOrigin);
        evaluator.eval(monitor, "import lang::rascal::\\syntax::Rascal;", commandOrigin);
        evaluator.eval(monitor, "bool inspectModule(Module m) = Module n := m && n is \\default && n has header && n has body && \"<n.header.name>\" == \"Tiny\";", commandOrigin);
        List<Object> results = new ArrayList<>();
        for (JsonElement item : JsonParser.parseString(Files.readString(Path.of(args[0]))).getAsJsonArray()) {
            JsonObject test = item.getAsJsonObject();
            Map<String,Object> result = new TreeMap<>();
            result.put("name", test.get("name").getAsString());
            String source = test.get("source").getAsString();
            String entry = test.get("entry").getAsString();
            String uri = test.get("uri").getAsString();
            result.put("entry", entry);
            result.put("uri", uri);
            result.put("sourceSha256", test.get("sourceSha256").getAsString());
            long start = System.nanoTime();
            try {
                IValue value = evaluator.eval(monitor, "parse(#" + entry + "," + JSON.toJson(source) + ",|" + uri + "|);", commandOrigin).getValue();
                ITree tree = (ITree)value;
                result.put("tree", canonical(value));
                result.put("yield", TreeAdapter.yield(tree));
                result.put("type", value.getType().toString());
                result.put("top", TreeAdapter.isTop(tree));
                result.put("production", canonical(TreeAdapter.getProduction(tree)));
                if (entry.equals("Module")) {
                    IValue inspected = evaluator.eval(monitor, "inspectModule(parse(#Module," + JSON.toJson(source) + ",|" + uri + "|));", commandOrigin).getValue();
                    result.put("functionInspection", canonical(inspected));
                    if (!((IBool)inspected).getValue()) throw new IllegalStateException("Module field inspection failed");
                }
                if (!TreeAdapter.yield(tree).equals(source)) throw new IllegalStateException("Yield changed");
                if (!test.get("accepted").getAsBoolean()) throw new IllegalStateException("Invalid input accepted");
            } catch (org.rascalmpl.exceptions.Throw error) {
                result.put("exception", canonical(error.getException()));
                if (test.get("accepted").getAsBoolean()) throw error;
            }
            result.put("elapsedMs", (System.nanoTime()-start)/1_000_000.0);
            System.err.println("Recorded " + result.get("name") + " (" + entry + ")");
            results.add(result);
        }
        Files.writeString(Path.of(args[1]), new GsonBuilder().disableHtmlEscaping().create().toJson(results)+"\n");
    }
}
