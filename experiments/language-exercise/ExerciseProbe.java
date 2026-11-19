import java.io.PrintWriter;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.exceptions.Throw;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.interpreter.asserts.Ambiguous;
import org.rascalmpl.interpreter.staticErrors.StaticError;
import org.rascalmpl.interpreter.utils.Modules;
import org.rascalmpl.library.lang.rascal.syntax.RascalParser;
import org.rascalmpl.parser.Parser;
import org.rascalmpl.parser.gtd.exception.ParseError;
import org.rascalmpl.parser.gtd.result.out.DefaultNodeFlattener;
import org.rascalmpl.parser.gtd.result.out.INodeFlattener;
import org.rascalmpl.parser.uptr.UPTRNodeFactory;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIUtil;
import org.rascalmpl.values.parsetrees.ITree;
import org.rascalmpl.values.parsetrees.TreeAdapter;
import io.usethesource.vallang.IBool;
import io.usethesource.vallang.ISourceLocation;
import io.usethesource.vallang.IValue;

/** Extract source spans and execute the unchanged fixture with the pinned reference. */
public final class ExerciseProbe {
    private static final Gson JSON = new GsonBuilder().setPrettyPrinting().serializeNulls().create();
    private static final String SOURCE = "modules/lang/rascal/tests/functionality/LanguageExercise.rsc";

    private static ITree arg(ITree tree, String name) {
        return TreeAdapter.getArg(tree, name);
    }

    private static String cons(ITree tree) {
        return TreeAdapter.getConstructorName(tree);
    }

    private static String canonicalName(ITree tree) {
        String name = TreeAdapter.yield(tree);
        return name.startsWith("\\") ? name.substring(1) : name;
    }

    private static String qualifiedName(ITree tree) {
        List<String> names = new ArrayList<>();
        for (IValue name : TreeAdapter.getListASTArgs(arg(tree, "names"))) {
            names.add(canonicalName((ITree) name));
        }
        return String.join("::", names);
    }

    private static String slice(String source, ISourceLocation location) {
        int start = source.offsetByCodePoints(0, location.getOffset());
        int end = source.offsetByCodePoints(start, location.getLength());
        return source.substring(start, end);
    }

    private static String sha256(Path source) throws Exception {
        byte[] digest = MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(source));
        StringBuilder hex = new StringBuilder();
        for (byte value : digest) hex.append(String.format("%02x", value & 255));
        return hex.toString();
    }

    private static void write(Path path, JsonObject value) throws Exception {
        Files.writeString(path, JSON.toJson(value) + "\n", StandardCharsets.UTF_8);
    }

    private static JsonObject declaration(ITree tree, boolean grammar, String source) {
        ISourceLocation location = TreeAdapter.getLocation(tree);
        String fragment = slice(source, location);
        if (!fragment.equals(TreeAdapter.yield(tree))) {
            throw new IllegalStateException("Source span differs from tree yield: " + location);
        }
        String kind = grammar ? "grammar" : cons(tree);
        String name = null;
        boolean test = false;
        if (grammar) {
            name = canonicalName(arg(arg(tree, "defined"), "nonterminal"));
        } else if (kind.equals("function")) {
            ITree signature = arg(arg(tree, "functionDeclaration"), "signature");
            name = canonicalName(arg(signature, "name"));
            for (IValue modifier : TreeAdapter.getListASTArgs(arg(arg(signature, "modifiers"), "modifiers"))) {
                if (cons((ITree) modifier).equals("test")) test = true;
            }
        } else if (kind.equals("alias") || kind.equals("data") || kind.equals("dataAbstract")) {
            name = qualifiedName(arg(arg(tree, "user"), "name"));
            if (kind.equals("dataAbstract")) kind = "data";
        } else if (kind.equals("variable")) {
            var variables = TreeAdapter.getListASTArgs(arg(tree, "variables"));
            if (variables.length() == 1) name = canonicalName(arg((ITree) variables.get(0), "name"));
        }
        if (test && !fragment.startsWith("test ")) {
            throw new IllegalStateException("Test does not start with the required modifier: " + location);
        }
        JsonObject result = new JsonObject();
        result.addProperty("name", name);
        result.addProperty("kind", kind);
        result.addProperty("offset", location.getOffset());
        result.addProperty("length", location.getLength());
        result.addProperty("line", location.getBeginLine());
        result.addProperty("source", fragment);
        result.addProperty("command", test ? fragment.substring(5) : fragment);
        result.addProperty("test", test);
        return result;
    }

    private static void extract(Path here) throws Exception {
        Path path = here.resolve(SOURCE);
        String source = Files.readString(path);
        ITree parsed = new RascalParser().parse(Parser.START_MODULE, path.toUri(), source.toCharArray(),
            INodeFlattener.UNLIMITED_AMB_DEPTH,
            new DefaultNodeFlattener<>(), new UPTRNodeFactory(true));
        ITree module = TreeAdapter.getStartTop(parsed);
        List<JsonObject> declarations = new ArrayList<>();
        for (IValue value : TreeAdapter.getListASTArgs(arg(arg(module, "header"), "imports"))) {
            ITree item = (ITree) value;
            if (cons(item).equals("syntax")) declarations.add(declaration(arg(item, "syntax"), true, source));
        }
        ITree main = null;
        for (IValue value : TreeAdapter.getListASTArgs(arg(arg(module, "body"), "toplevels"))) {
            ITree tree = arg((ITree) value, "declaration");
            JsonObject item = declaration(tree, false, source);
            declarations.add(item);
            if (item.get("kind").getAsString().equals("function")
                    && item.get("name").getAsString().equals("main")) main = tree;
        }
        declarations.sort(Comparator.comparingInt(d -> d.get("offset").getAsInt()));
        JsonArray items = new JsonArray();
        JsonArray tests = new JsonArray();
        int previousEnd = 0;
        for (int index = 0; index < declarations.size(); index++) {
            JsonObject item = declarations.get(index);
            int offset = item.get("offset").getAsInt();
            if (offset < previousEnd) throw new IllegalStateException("Declaration spans overlap");
            previousEnd = offset + item.get("length").getAsInt();
            String id = String.format("decl-%03d", index);
            JsonObject entry = new JsonObject();
            entry.addProperty("id", id);
            for (var field : item.entrySet()) entry.add(field.getKey(), field.getValue());
            items.add(entry);
            if (item.get("test").getAsBoolean()) {
                JsonObject test = new JsonObject();
                test.add("name", item.get("name"));
                test.addProperty("declaration", id);
                test.add("line", item.get("line"));
                tests.add(test);
            }
        }
        JsonObject inventory = new JsonObject();
        inventory.addProperty("source", SOURCE);
        inventory.addProperty("sha256", sha256(path));
        inventory.addProperty("module", Modules.getName(module));
        inventory.add("declarations", items);
        inventory.add("tests", tests);
        write(here.resolve("inventory.json"), inventory);
        System.err.println("Wrote inventory: " + items.size() + " declarations, " + tests.size() + " tests");
        checkMain(here, main, tests);
    }

    private static void checkMain(Path here, ITree main, JsonArray tests) throws Exception {
        if (main == null) throw new IllegalStateException("No main declaration");
        JsonArray entries = new JsonArray();
        int index = 0;
        for (IValue value : TreeAdapter.getListASTArgs(arg(arg(arg(main, "functionDeclaration"), "body"), "statements"))) {
            ITree statement = (ITree) value;
            if (cons(statement).equals("return")) {
                if (!TreeAdapter.yield(arg(statement, "statement")).equals("0;")) {
                    throw new IllegalStateException("Unexpected main return: " + TreeAdapter.yield(statement));
                }
                continue;
            }
            if (!cons(statement).equals("assertWithMessage")) {
                throw new IllegalStateException("Unexpected main statement: " + cons(statement));
            }
            ITree call = arg(statement, "expression");
            if (!cons(call).equals("callOrTree") || !TreeAdapter.getListASTArgs(arg(call, "arguments")).isEmpty()) {
                throw new IllegalStateException("Main assertion does not call a zero-argument test");
            }
            String name = qualifiedName(arg(arg(call, "expression"), "qualifiedName"));
            if (index >= tests.size() || !tests.get(index).getAsJsonObject().get("name").getAsString().equals(name)
                    || !TreeAdapter.yield(arg(statement, "message")).equals("\"" + name + "\"")) {
                throw new IllegalStateException("Main/test mismatch at " + TreeAdapter.getLocation(statement));
            }
            JsonObject entry = tests.get(index++).getAsJsonObject().deepCopy();
            entry.addProperty("mainLine", TreeAdapter.getLocation(statement).getBeginLine());
            entries.add(entry);
        }
        if (index != tests.size()) throw new IllegalStateException("Main omits tests");
        JsonObject check = new JsonObject();
        check.addProperty("status", "passed");
        check.addProperty("mainLine", TreeAdapter.getLocation(main).getBeginLine());
        check.add("entries", entries);
        write(here.resolve("build/main-consistency.json"), check);
        System.err.println("Main/test source-line check passed: " + index + " assertions");
    }

    private static JsonObject incomplete(String reason) {
        JsonObject result = new JsonObject();
        result.addProperty("status", "error");
        result.addProperty("error", "EvaluationIncomplete");
        result.addProperty("message", reason);
        return result;
    }

    private static JsonObject error(Throwable failure) {
        JsonObject result = new JsonObject();
        result.addProperty("status", "error");
        result.addProperty("error", failure.getClass().getSimpleName());
        result.addProperty("message", failure.getMessage());
        ISourceLocation location = null;
        if (failure instanceof StaticError) location = ((StaticError) failure).getLocation();
        if (failure instanceof ParseError) location = ((ParseError) failure).getLocation();
        if (failure instanceof Ambiguous) location = ((Ambiguous) failure).getLocation();
        if (failure instanceof Throw) location = ((Throw) failure).getLocation();
        if (location != null) result.addProperty("location", location.toString());
        failure.printStackTrace(System.err);
        return result;
    }

    private static void execute(Path here) throws Exception {
        JsonObject inventory = JSON.fromJson(Files.readString(here.resolve("inventory.json")), JsonObject.class);
        if (!sha256(here.resolve(SOURCE)).equals(inventory.get("sha256").getAsString())) {
            throw new IllegalStateException("Fixture hash differs from inventory");
        }
        String module = inventory.get("module").getAsString();
        JsonObject results = new JsonObject();
        results.add("sourceSha256", inventory.get("sha256"));
        results.add("moduleImport", incomplete("Module import did not complete"));
        JsonArray tests = new JsonArray();
        for (var value : inventory.getAsJsonArray("tests")) {
            JsonObject test = new JsonObject();
            test.add("name", value.getAsJsonObject().get("name"));
            test.addProperty("status", "blocked");
            test.addProperty("message", "Module import did not complete");
            tests.add(test);
        }
        results.add("tests", tests);
        Path output = here.resolve("reference-results.json");
        write(output, results);
        var monitor = new NullRascalMonitor();
        Evaluator evaluator = ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),
            new PrintWriter(System.err, true), new PrintWriter(System.err, true), monitor);
        evaluator.addRascalSearchPath(URIUtil.createFileLocation(here.resolve("modules")));
        try {
            evaluator.eval(monitor, "import " + module + ";", URIUtil.correctLocation("test", "", "/language-exercise/import"));
            JsonObject imported = new JsonObject();
            imported.addProperty("status", "passed");
            results.add("moduleImport", imported);
        } catch (Exception | AssertionError failure) {
            results.add("moduleImport", error(failure));
            for (var value : tests) value.getAsJsonObject().addProperty("message", "Module import failed. See moduleImport.");
            write(output, results);
            return;
        }
        for (var value : tests) {
            value.getAsJsonObject().addProperty("message", "Not executed. An earlier evaluation did not complete.");
        }
        write(output, results);
        for (int index = 0; index < tests.size(); index++) {
            String name = tests.get(index).getAsJsonObject().get("name").getAsString();
            JsonObject observation = incomplete("Test evaluation did not complete");
            observation.addProperty("name", name);
            tests.set(index, observation);
            write(output, results);
            try {
                var value = evaluator.eval(monitor, module + "::" + name + "()",
                    URIUtil.correctLocation("test", "", "/language-exercise/" + name)).getValue();
                observation = new JsonObject();
                observation.addProperty("name", name);
                observation.addProperty("value", value == null ? "void" : value.toString());
                if (!(value instanceof IBool)) {
                    observation.addProperty("status", "error");
                    observation.addProperty("error", "NonBooleanTestResult");
                } else {
                    observation.addProperty("status", ((IBool) value).getValue() ? "passed" : "failed");
                }
            } catch (Exception | AssertionError failure) {
                observation = error(failure);
                observation.addProperty("name", name);
            }
            tests.set(index, observation);
            write(output, results);
            System.err.println(observation.get("status").getAsString() + " " + name);
        }
    }

    public static void main(String[] args) throws Exception {
        for (Class<?> referenceClass : List.of(Evaluator.class, RascalParser.class)) {
            Path origin = Path.of(referenceClass.getProtectionDomain().getCodeSource().getLocation().toURI());
            if (!origin.toRealPath().equals(Path.of(args[2]).toRealPath())) {
                throw new IllegalStateException(referenceClass.getName() + " did not load from the pinned source build: " + origin);
            }
        }
        Path here = Path.of(args[1]).toAbsolutePath();
        if (args[0].equals("extract")) extract(here);
        else if (args[0].equals("execute")) execute(here);
        else throw new IllegalArgumentException("Use extract or execute");
    }
}
