import java.nio.file.*;
import java.io.*;
import java.util.*;
import com.google.gson.*;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIUtil;
import org.rascalmpl.semantics.dynamic.Import;

/** Check extension values and direct module-load errors. */
public class ModuleExtensionProbe {
  public static void main(String[] args) throws Exception {
    Path root = Path.of(args[0]);
    Path here = root.resolve("experiments/module-extension");
    Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    if (!origin.toRealPath().equals(root.resolve("references/rascal/target/classes").toRealPath())) throw new IllegalStateException("The evaluator is not the pinned build.");
    var monitor = new NullRascalMonitor();
    Evaluator eval = null;
    var results = new ArrayList<Map<String,Object>>();
    boolean passed = true;
    for (var item : JsonParser.parseString(Files.readString(here.resolve("cases.json"))).getAsJsonArray()) {
      var test = item.getAsJsonObject();
      if (eval == null || test.get("freshSession").getAsBoolean()) {
        eval = ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),new PrintWriter(System.err,true),new PrintWriter(System.err,true),monitor);
        eval.addRascalSearchPath(URIUtil.createFileLocation(here.resolve("modules")));
      }
      String name = test.get("name").getAsString();
      var location = URIUtil.correctLocation("test","","/extensions/"+name);
      var row = new LinkedHashMap<String,Object>();
      row.put("name",name);
      String actual = null, error = null;
      try {
        if (test.has("load")) {
          String module = test.get("load").getAsString();
          // The shell records load errors. A direct load exposes the rejection.
          var heap = eval.__getHeap();
          heap.addModule(new org.rascalmpl.interpreter.env.ModuleEnvironment(module,heap));
          var loaded = Import.loadModule(location,module,eval);
          var messages = new ArrayList<String>();
          try (var files = Files.list(here.resolve("modules"))) {
            for (Path file : files.collect(java.util.stream.Collectors.toList())) {
              String candidate = file.getFileName().toString().replace(".rsc", "");
              var environment = heap.getModule(candidate);
              if (environment != null) environment.streamLoadMessages().map(Object::toString).forEach(messages::add);
            }
          }
          row.put("loadMessages", messages);
          actual = "loaded";
          String text = String.join("\n",messages);
          if (text.contains("Extend cycle detected")) error = "CyclicExtend";
          else if (text.contains("CyclicImportExtend") || text.contains("import/extend") || text.contains("Import/extend")) error = "CyclicImportExtend";
        } else {
          var value = eval.eval(monitor,test.get("command").getAsString(),location).getValue();
          actual = value == null ? "void" : value.toString();
        }
      } catch (Throwable failure) {
        error = failure.getClass().getSimpleName();
        row.put("message",failure.toString());
      }
      boolean ok = test.has("expectedError") ? test.get("expectedError").getAsString().equals(error) : test.get("expected").getAsString().equals(actual) && error == null;
      row.put("actual",actual); row.put("error",error); row.put("passed",ok);
      results.add(row); passed &= ok;
      System.err.println((ok ? "PASS " : "FAIL ")+name+" "+row);
    }
    Files.writeString(here.resolve("reference-results.json"),new GsonBuilder().setPrettyPrinting().create().toJson(results)+"\n");
    if (!passed) throw new IllegalStateException("An extension probe failed.");
  }
}
