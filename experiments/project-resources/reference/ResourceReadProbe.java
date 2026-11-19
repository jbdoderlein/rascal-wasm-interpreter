import java.io.PrintWriter;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.charset.Charset;
import java.util.*;
import com.google.gson.*;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.*;
import org.rascalmpl.values.ValueFactoryFactory;
import org.rascalmpl.exceptions.Throw;
import io.usethesource.vallang.*;

public class ResourceReadProbe {
    public static void main(String[] args) throws Exception {
        Path home = Path.of(args[0]).toAbsolutePath();
        Path classes = Path.of(args[1]).toRealPath();
        Path loaded = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI()).toRealPath();
        if (!classes.equals(loaded)) throw new IllegalStateException("Unexpected evaluator: " + loaded);
        URIResolverRegistry.getInstance().registerLogical(new ILogicalSourceLocationResolver() {
            public String scheme() { return "project"; }
            public String authority() { return "resource-reference"; }
            public ISourceLocation resolve(ISourceLocation input) throws java.io.IOException {
                return ValueFactoryFactory.getValueFactory().sourceLocation(home.resolve("fixtures").resolve(input.getPath().substring(1)).toUri());
            }
        });
        var monitor = new NullRascalMonitor();
        Evaluator evaluator = ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),
            new PrintWriter(System.err, true), new PrintWriter(System.err, true), monitor);
        evaluator.addRascalSearchPath(URIUtil.createFileLocation(home.resolve("fixtures")));
        String[] setup = {"import IO;", "import ParseTree;", "import ResourceGrammar;"};
        for (String command : setup) evaluator.eval(monitor, command, URIUtil.correctLocation("test", "", "/resource/setup"));
        Gson gson = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();
        JsonArray cases = JsonParser.parseString(Files.readString(home.resolve("cases.json"))).getAsJsonArray();
        JsonArray results = new JsonArray();
        boolean passed = true;
        for (JsonElement item : cases) {
            JsonObject test = item.getAsJsonObject();
            String name = test.get("name").getAsString();
            JsonObject result = test.deepCopy();
            try {
                var value = evaluator.eval(monitor, test.get("command").getAsString(), URIUtil.correctLocation("test", "", "/resource/" + name));
                result.addProperty("actual", value.getValue().toString());
            } catch (Throw failure) {
                result.addProperty("error", "Throw");
                result.addProperty("actual", failure.getException().toString());
                result.addProperty("constructor", ((IConstructor) failure.getException()).getName());
                result.addProperty("errorLocation", failure.getLocation().toString());
            } catch (Exception failure) {
                result.addProperty("error", failure.getClass().getSimpleName());
                result.addProperty("actual", failure.getMessage());
            }
            boolean ok = test.has("expected") && test.get("expected").equals(result.get("actual"));
            if (test.has("expectedConstructor")) ok = test.get("expectedConstructor").equals(result.get("constructor"));
            if (test.has("expectedError")) ok = test.get("expectedError").equals(result.get("error"));
            if (test.has("expectedLocation")) ok &= test.get("expectedLocation").getAsString().replace("{CLASSES}", classes.toString()).equals(result.get("errorLocation").getAsString());
            result.addProperty("passed", ok);
            passed &= ok;
            results.add(result);
            System.err.println(name + ": " + result.get("actual"));
        }
        Files.writeString(home.resolve("results.json"), gson.toJson(results) + "\n");
        Files.writeString(home.resolve("jvm.json"), "{\"evaluator\":" + gson.toJson(loaded.toString()) + ",\"defaultCharset\":" + gson.toJson(Charset.defaultCharset().name()) + "}\n");
        if (!passed) System.exit(1);
    }
}
