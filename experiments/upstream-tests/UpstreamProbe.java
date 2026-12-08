import java.io.PrintWriter;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.Map;
import java.util.Random;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import io.usethesource.vallang.IBool;
import io.usethesource.vallang.IString;
import io.usethesource.vallang.IValueFactory;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.exceptions.Throw;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.interpreter.result.AbstractFunction;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.test.infrastructure.QuickCheck;
import org.rascalmpl.uri.URIUtil;

/** Read and execute the deterministic tests in unchanged upstream modules. */
public final class UpstreamProbe {
    private static final class ExpectedException extends QuickCheck {
        ExpectedException(IValueFactory factory) {
            super(new Random(0), factory);
        }

        boolean matches(String name, Throwable thrown) {
            return wasExpectedException(name, thrown);
        }
    }

    private static JsonObject record(String status) {
        var result = new JsonObject();
        result.addProperty("status", status);
        return result;
    }

    private static void describeFailure(JsonObject result, Throwable failure) {
        result.addProperty("error", failure.getClass().getSimpleName());
        result.addProperty("message", failure.getMessage());
    }

    private static JsonObject checkModule(Path library, String path) throws Exception {
        String module = path.substring(0, path.length() - 4).replace("/", "::");
        var result = new JsonObject();
        result.addProperty("module", module);
        result.addProperty("path", path);
        byte[] digest = MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(library.resolve(path)));
        var hash = new StringBuilder();
        for (byte value : digest) hash.append(String.format("%02x", value & 255));
        result.addProperty("sha256", hash.toString());
        var tests = new JsonArray();
        result.add("tests", tests);

        var monitor = new NullRascalMonitor();
        var output = new PrintWriter(System.err, true);
        Evaluator evaluator = ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(), output, output, monitor);
        evaluator.addRascalSearchPath(URIUtil.createFileLocation(library));
        try {
            evaluator.eval(monitor, "import " + module + ";", URIUtil.correctLocation("test", "", "/upstream/import"));
        } catch (Exception | AssertionError | StackOverflowError failure) {
            var load = record("error");
            describeFailure(load, failure);
            result.add("load", load);
            return result;
        }
        result.add("load", record("loaded"));
        var environment = evaluator.getHeap().getModule(module);
        var functions = new ArrayList<>(environment.getTests());
        functions.sort(Comparator.comparingInt(f -> f.getAst().getLocation().getOffset()));
        var names = new HashMap<String, Integer>();
        for (AbstractFunction f : functions) names.merge(f.getName(), 1, Integer::sum);
        var exception = new ExpectedException(evaluator.__getVf());
        for (AbstractFunction f : functions) {
            String name = f.getName();
            String skip = skipReason(f, environment.isFunctionPrivate(name), names.get(name) > 1);
            JsonObject observation;
            if (skip != null) {
                observation = record("skipped");
                observation.addProperty("reason", skip);
            } else {
                String expected = null;
                try {
                    if (f.hasTag(QuickCheck.EXPECT_TAG)) {
                        expected = ((IString) f.getTag(QuickCheck.EXPECT_TAG)).getValue();
                    }
                    var value = f.call(Map.of());
                    boolean passed = expected == null && value instanceof IBool && ((IBool) value).getValue();
                    observation = record(passed ? "passed" : "failed");
                    observation.addProperty("value", value == null ? "void" : value.toString());
                } catch (Exception | AssertionError | StackOverflowError failure) {
                    boolean matched = exception.matches(expected, failure);
                    observation = record(matched ? "passed" : "error");
                    if (matched) observation.addProperty("exception_kind", failure instanceof Throw ? "rascal" : "jvm");
                    describeFailure(observation, failure);
                }
                if (expected != null) observation.addProperty("expected", expected);
            }
            observation.addProperty("name", name);
            observation.addProperty("line", f.getAst().getLocation().getBeginLine());
            tests.add(observation);
        }
        return result;
    }

    private static String skipReason(AbstractFunction f, boolean privateTest, boolean overloaded) {
        for (String tag : new String[]{"ignore", "Ignore", "ignoreInterpreter", "IgnoreInterpreter"}) {
            if (f.hasTag(tag)) return "ignored";
        }
        if (f.getArity() != 0 || f.hasVarArgs()) return "property_test";
        if (privateTest) return "private";
        if (overloaded) return "overloaded_test_name";
        return null;
    }

    public static void main(String[] args) throws Exception {
        Path classes = Path.of(args[0]).toRealPath();
        Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI()).toRealPath();
        if (!origin.equals(classes)) throw new IllegalStateException("The evaluator did not load from the requested reference build.");
        Path library = Path.of(args[1]).toAbsolutePath();
        var modules = new JsonArray();
        for (int i = 3; i < args.length; i++) modules.add(checkModule(library, args[i]));
        Files.writeString(Path.of(args[2]), new GsonBuilder().setPrettyPrinting().create().toJson(modules) + "\n");
    }
}
