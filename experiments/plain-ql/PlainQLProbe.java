import java.nio.file.*;
import java.io.*;
import java.util.*;
import com.google.gson.*;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIUtil;
import io.usethesource.vallang.*;

/** Record plain QL values through the pinned evaluator. Do not start a server. */
public class PlainQLProbe {
  public static void main(String[] args) throws Exception {
    Path root = Path.of(args[0]).toAbsolutePath();
    Path output = root.resolve("experiments/plain-ql");
    Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    if (!origin.toRealPath().equals(root.resolve("references/rascal/target/classes").toRealPath())) {
      throw new IllegalStateException("The evaluator did not load from the pinned source build.");
    }
    var monitor = new NullRascalMonitor();
    Evaluator eval = ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),
        new PrintWriter(System.err, true), new PrintWriter(System.err, true), monitor);
    // No sibling source path and no project resource resolver.
    eval.addRascalSearchPath(URIUtil.createFileLocation(root.resolve("examples/plain-ql/generated/modules")));
    var cases = JsonParser.parseString(Files.readString(output.resolve("cases.json"))).getAsJsonArray();
    List<Map<String, Object>> results = new ArrayList<>();
    boolean failed = false;
    for (var item : cases) {
      var c = item.getAsJsonObject();
      String name = c.get("name").getAsString();
      String command = c.get("command").getAsString();
      Map<String, Object> row = new LinkedHashMap<>();
      row.put("name", name);
      row.put("command", command);
      try {
        IValue value = eval.eval(monitor, command, URIUtil.correctLocation("test", "", "/plain-ql/" + name)).getValue();
        row.put("status", "success");
        if (c.has("artifact")) {
          String file = c.get("artifact").getAsString();
          Files.writeString(output.resolve(file), ((IString) value).getValue());
          row.put("artifact", file);
        } else if (value == null || value instanceof IBool || value instanceof IInteger) {
          row.put("actual", value == null ? "void" : value.toString());
        } else {
          row.put("actual_type", value.getType().toString());
        }
        if (c.has("expect")) {
          boolean passed = value != null && value.toString().equals(c.get("expect").getAsString());
          row.put("passed", passed);
          failed |= !passed;
        }
      } catch (Throwable error) {
        row.put("status", "error");
        row.put("class", error.getClass().getSimpleName());
        row.put("message", error.toString());
        failed = true;
      }
      results.add(row);
      System.err.println(name + ": " + row.get("status"));
      if (failed) break;
    }
    var gson = new GsonBuilder().setPrettyPrinting().create();
    Files.writeString(output.resolve("reference-results.json"), gson.toJson(results) + "\n");
    if (failed) throw new IllegalStateException("A plain QL reference check failed.");
    var report = JsonParser.parseString(Files.readString(root.resolve("examples/plain-ql/generated/dependency-report.json"))).getAsJsonObject();
    Set<String> nativeModules = new HashSet<>();
    for (var module : report.getAsJsonArray("native_modules")) nativeModules.add(module.getAsString());
    Set<String> visited = new TreeSet<>();
    List<String> pending = new ArrayList<>(List.of("plainql::App"));
    for (int i = 0; i < pending.size(); i++) {
      String name = pending.get(i);
      if (name.startsWith("spacetime::")) throw new IllegalStateException("SpaceTime dependency: " + name);
      if (nativeModules.contains(name) || !visited.add(name)) continue;
      var env = eval.__getHeap().getModule(name);
      if (env == null) throw new IllegalStateException("Module not loaded: " + name);
      pending.addAll(env.getImports());
      pending.addAll(env.getExtends());
    }
    Files.writeString(output.resolve("loaded-closure.json"), gson.toJson(visited) + "\n");
  }
}
