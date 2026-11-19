import java.nio.file.*;
import java.io.*;
import java.util.*;
import com.google.gson.*;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIUtil;
import org.rascalmpl.uri.URIResolverRegistry;
import org.rascalmpl.uri.project.ProjectURIResolver;
import io.usethesource.vallang.IString;
public class FrameSourceProbe {
  public static void main(String[] args) throws Exception {
    Path root=Path.of(args[0]).toAbsolutePath(), out=root.resolve("experiments/spacetime-frame");
    Path origin=Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    if(!origin.toRealPath().equals(root.resolve("references/rascal/target/classes").toRealPath())) throw new IllegalStateException("Unpinned evaluator origin");
    URIResolverRegistry.getInstance().registerLogical(new ProjectURIResolver(URIUtil.createFileLocation(root.resolve("examples/spacetime-ql/generated/project")),"spacetime"));
    var monitor=new NullRascalMonitor();
    Evaluator eval=ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),new PrintWriter(System.err,true),new PrintWriter(System.err,true),monitor);
    for(Path path:List.of(root.resolve("references/salix-core/src/main/rascal"),root.resolve("examples/spacetime-ql/generated/modules"),out.resolve("modules")))eval.addRascalSearchPath(URIUtil.createFileLocation(path));
    var observations=new ArrayList<Map<String,Object>>();
    String[][] cases={{"content","import Content;"},{"json","import lang::json::IO;"},{"module","import browser::SpacetimeQL;"},{"factory","Content ql=main();"},{"boot-html","ql.callback(get(\"/\")).content;"},{"init-json","asJSON(ql.callback(get(\"/QL/init\")).val);"}};
    for(var item:cases){
      var value=eval.eval(monitor,item[1],URIUtil.correctLocation("test","","/frame-prototype/"+item[0])).getValue();
      if(value instanceof IString)Files.writeString(out.resolve("reference-"+item[0]+(item[0].endsWith("json")?".json":".html")),((IString)value).getValue());
      observations.add(Map.of("name",item[0],"command",item[1],"passed",true));
    }
    Files.writeString(out.resolve("reference-results.json"),new GsonBuilder().setPrettyPrinting().create().toJson(observations)+"\n");
  }
}
