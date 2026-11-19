import java.io.PrintWriter;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.interpreter.staticErrors.StaticError;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIUtil;

public class ReferenceProbe {
    static class Case {
        String name;
        String command;
        String expected;
        String expectedError;
        String category;
        boolean freshSession;
    }

    static class Observation {
        String name;
        String command;
        String expected;
        String actual;
        String error;
        String errorLocation;
        String category;
        boolean passed;
    }

    static Evaluator evaluator(String[] args, NullRascalMonitor monitor) throws Exception {
        Evaluator evaluator = ShellEvaluatorFactory.getBasicEvaluator(
            Reader.nullReader(), new PrintWriter(System.err, true),
            new PrintWriter(System.err, true), monitor);
        evaluator.addRascalSearchPath(URIUtil.createFileLocation(Path.of(args[1]).toAbsolutePath()));
        evaluator.addRascalSearchPath(URIUtil.createFileLocation(Path.of(args[4]).toAbsolutePath()));
        return evaluator;
    }

    public static void main(String[] args) throws Exception {
        Path origin = Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
        if (!origin.toRealPath().equals(Path.of(args[3]).toRealPath())) {
            throw new IllegalStateException("Evaluator did not load from the pinned source build: " + origin);
        }
        Gson json = new GsonBuilder().setPrettyPrinting().create();
        Case[] cases = json.fromJson(Files.readString(Path.of(args[0])), Case[].class);
        var monitor = new NullRascalMonitor();
        Evaluator evaluator = evaluator(args, monitor);
        List<Observation> results = new ArrayList<>();
        boolean passed = true;
        for (Case test : cases) {
            if (test.freshSession) evaluator = evaluator(args, monitor);
            Observation result = new Observation();
            result.name = test.name;
            result.category = test.category == null ? "acceptance" : test.category;
            result.command = test.command;
            result.expected = test.expectedError == null ? test.expected : test.expectedError;
            try {
                var value = evaluator.eval(monitor, test.command,
                    URIUtil.correctLocation("test", "", "/repl/" + test.name));
                result.actual = value.getValue() == null ? "void" : value.getValue().toString();
                result.passed = test.expectedError == null && result.actual.equals(test.expected);
            } catch (org.rascalmpl.interpreter.asserts.Ambiguous failure) {
                result.error = failure.getClass().getSimpleName();
                result.actual = failure.getMessage();
                result.errorLocation = failure.getLocation().toString();
                result.passed = test.expectedError != null && test.expectedError.equals(result.error);
            } catch (Exception failure) {
                result.error = failure.getClass().getSimpleName();
                result.actual = failure.getMessage();
                if (failure instanceof org.rascalmpl.parser.gtd.exception.ParseError) {
                    result.errorLocation = ((org.rascalmpl.parser.gtd.exception.ParseError) failure).getLocation().toString();
                }
                if (failure instanceof StaticError) {
                    result.errorLocation = ((StaticError) failure).getLocation().toString();
                }
                result.passed = test.expectedError != null && test.expectedError.equals(result.error);
            }
            passed &= result.passed;
            results.add(result);
            System.err.println((result.passed ? "PASS " : "FAIL ") + result.name);
        }
        Files.writeString(Path.of(args[2]), json.toJson(results) + "\n");
        if (!passed) System.exit(1);
    }
}
