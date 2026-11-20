import java.io.PrintWriter;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import com.google.gson.GsonBuilder;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIResolverRegistry;
import org.rascalmpl.uri.URIUtil;
import org.rascalmpl.uri.project.ProjectURIResolver;
import io.usethesource.vallang.IString;
import io.usethesource.vallang.IValue;

public class QLBranchProbe {
  public static void main(String[] args) throws Exception {
    Path root = Path.of(args[0]).toAbsolutePath();
    Path generated = root.resolve("examples/spacetime-dsls/generated");
    Path output = root.resolve("experiments/spacetime-dsls/build/applications");
    Files.createDirectories(output);
    Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    if (!origin.toRealPath().equals(root.resolve("references/rascal/target/classes").toRealPath())) {
      throw new IllegalStateException("Unpinned evaluator origin");
    }
    URIResolverRegistry.getInstance().registerLogical(new ProjectURIResolver(URIUtil.createFileLocation(generated.resolve("project")), "spacetime"));
    var rows = new ArrayList<Map<String, Object>>();
    for (String label : List.of("QL")) {
      var monitor = new NullRascalMonitor();
      Evaluator eval = ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(), new PrintWriter(System.err, true), new PrintWriter(System.err, true), monitor);
      eval.addRascalSearchPath(URIUtil.createFileLocation(root.resolve("stdlib")));
      eval.addRascalSearchPath(URIUtil.createFileLocation(generated.resolve("modules")));
      String[][] commands = {
        {"content", "import Content;"},
        {"json", "import lang::json::IO;"},
        {"module", "import browser::Spacetime" + label + ";"},
        {"factory", "Content gallery=main();"},
        {"boot", "Response boot=gallery.callback(get(\"/\"));"},
        {"document", "boot.content;"},
        {"init", "asJSON(gallery.callback(get(\"/" + label + "/init\")).val);"},
        {"event0", "asJSON(gallery.callback(get(\"/QL/msg\", parameters=(\"payload\": \"{\\\"id\\\":5,\\\"maps\\\":\\\"6\\\",\\\"type\\\":\\\"nothing\\\"}\"))).val);"},
        {"event1", "asJSON(gallery.callback(get(\"/QL/msg\", parameters=(\"payload\": \"{\\\"id\\\":12,\\\"maps\\\":\\\"\\\",\\\"type\\\":\\\"string\\\",\\\"value\\\":\\\"0\\\"}\"))).val);"},
        {"event2", "asJSON(gallery.callback(get(\"/QL/msg\", parameters=(\"payload\": \"{\\\"id\\\":11,\\\"maps\\\":\\\"\\\",\\\"type\\\":\\\"string\\\",\\\"value\\\":\\\"form \\\\\\\"Tax Office branch\\\\\\\" { \\\\n  \\\\\\\"Did you dfkkjbuy a house in 2010?\\\\\\\"\\\\n    hasBoughtHouse: boolean\\\\n  \\\\n  \\\\\\\"Did dnter a loan?\\\\\\\"\\\\n    hasMaintLoan: boolean\\\\n    \\\\n  \\\\\\\"Did you sell a house in 2010?\\\\\\\"\\\\n    hasoldHouse: boolean \\\\n\\\\n   \\\\n  if (hasoldHouse) {\\\\n    \\\\\\\"What was the selling price?\\\\\\\"\\\\n      sellingPrice: integer\\\\n    \\\\\\\"Private debts for the sold house:\\\\\\\"\\\\n      privateDebt: integer\\\\n    \\\\\\\"Value residue:\\\\\\\"\\\\n      valueResidue: integer = sellingPrice - privateDebt\\\\n      \\\\n  }\\\\n}\\\"}\"))).val);"},
        {"event3", "asJSON(gallery.callback(get(\"/QL/msg\", parameters=(\"payload\": \"{\\\"id\\\":18,\\\"maps\\\":\\\"\\\",\\\"type\\\":\\\"nothing\\\"}\"))).val);"},
      };
      for (String[] command : commands) {
        var row = new LinkedHashMap<String, Object>();
        row.put("dsl", label);
        row.put("stage", command[0]);
        row.put("command", command[1]);
        try {
          IValue value = eval.eval(monitor, command[1], URIUtil.correctLocation("test", "", "/gallery/" + label + "/" + command[0])).getValue();
          row.put("passed", true);
          if (value instanceof IString) {
            String text = ((IString)value).getValue();
            Path artifact = output.resolve(label + "-" + command[0] + (command[0].equals("init") ? ".json" : ".html"));
            Files.writeString(artifact, text);
            row.put("characters", text.length());
            row.put("artifact", root.relativize(artifact).toString());
          } else {
            row.put("type", value == null ? "void" : value.getType().toString());
          }
        } catch (Throwable error) {
          row.put("passed", false);
          row.put("error", error.toString());
        }
        rows.add(row);
        System.err.println(label + " " + command[0] + ": " + row.get("passed"));
        if (Boolean.FALSE.equals(row.get("passed"))) break;
      }
    }
    Files.writeString(root.resolve("experiments/spacetime-dsls/ql-branch-reference-results.json"), new GsonBuilder().setPrettyPrinting().create().toJson(rows) + "\n");
  }
}
