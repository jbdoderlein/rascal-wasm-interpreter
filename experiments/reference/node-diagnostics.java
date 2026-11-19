import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.Map;
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.exceptions.Throw;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.interpreter.staticErrors.StaticError;
import org.rascalmpl.uri.URIUtil;

// Add runtime locations to the observations from the unchanged ReferenceProbe.
class NodeDiagnostics extends ReferenceProbe {
    public static void main(String[] args) throws Exception {
        Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        if (!origin.toRealPath().equals(Path.of(args[3]).toRealPath())) {
            throw new IllegalStateException("Evaluator origin differs: " + origin);
        }
        Gson json = new GsonBuilder().setPrettyPrinting().create();
        Case[] cases = json.fromJson(Files.readString(Path.of(args[0])), Case[].class);
        var monitor = new NullRascalMonitor();
        Evaluator evaluator = evaluator(args, monitor);
        var results = new ArrayList<Map<String, Object>>();
        for (Case test : cases) {
            if (!"setup".equals(test.category) && test.expectedError == null) continue;
            var result = new LinkedHashMap<String, Object>();
            try {
                evaluator.eval(monitor, test.command, URIUtil.correctLocation("test", "", "/repl/" + test.name));
                if (test.expectedError != null) throw new AssertionError("Error did not occur: " + test.name);
            } catch (Exception failure) {
                result.put("name", test.name);
                result.put("command", test.command);
                result.put("class", failure.getClass().getName());
                var codeSource = failure.getClass().getProtectionDomain().getCodeSource();
                result.put("classOrigin", codeSource == null ? "JDK module java.base" : codeSource.getLocation().toString());
                result.put("message", failure.getMessage());
                if (failure instanceof Throw) {
                    result.put("exceptionValue", ((Throw) failure).getException().toString());
                    result.put("location", ((Throw) failure).getLocation().toString());
                } else if (failure instanceof StaticError) {
                    result.put("location", ((StaticError) failure).getLocation().toString());
                }
                var frames = new ArrayList<String>();
                for (var frame : failure.getStackTrace()) {
                    if (frames.size() == 4) break;
                    frames.add(frame.toString());
                }
                result.put("frames", frames);
                results.add(result);
            }
        }
        Files.writeString(Path.of(args[2]), json.toJson(results) + "\n");
    }
}
