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
public class EventProbe {
  public static void main(String[] args) throws Exception {
    Path root=Path.of(args[0]).toAbsolutePath(),out=root.resolve("experiments/spacetime-ql/events");
    Path origin=Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    if(!origin.toRealPath().equals(root.resolve("references/rascal/target/classes").toRealPath()))throw new IllegalStateException("Unpinned evaluator origin");
    URIResolverRegistry.getInstance().registerLogical(new ProjectURIResolver(URIUtil.createFileLocation(root.resolve("examples/spacetime-ql/generated/project")),"spacetime"));
    var monitor=new NullRascalMonitor();
    Evaluator eval=ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),new PrintWriter(System.err,true),new PrintWriter(System.err,true),monitor);
    for(Path path:List.of(root.resolve("references/salix-core/src/main/rascal"),root.resolve("examples/spacetime-ql/generated/modules")))eval.addRascalSearchPath(URIUtil.createFileLocation(path));
    for(String code:List.of("import Content;","import lang::json::IO;","import browser::SpacetimeQL;","Content ql=main();","Response currentResponse=plain(\"\");"))eval.eval(monitor,code,URIUtil.correctLocation("test","","/spacetime-events/setup"));
    JsonArray requests=JsonParser.parseString(Files.readString(out.resolve("requests.json"))).getAsJsonArray();
    var results=new ArrayList<Map<String,Object>>();var gson=new Gson();int index=0;
    for(var request:requests){
      JsonObject item=request.getAsJsonObject();StringJoiner fields=new StringJoiner(", ");
      if(item.has("parameters"))for(var entry:item.getAsJsonObject("parameters").entrySet())fields.add(gson.toJson(entry.getKey())+":"+gson.toJson(entry.getValue().getAsString()));
      String code="currentResponse=ql.callback(get("+gson.toJson(item.get("path").getAsString())+",parameters=("+fields.toString()+")));";
      eval.eval(monitor,code,URIUtil.correctLocation("test","","/spacetime-events/"+index));
      var value=eval.eval(monitor,"currentResponse is jsonResponse ? asJSON(currentResponse.val) : currentResponse.content;",URIUtil.correctLocation("test","","/spacetime-events/body"+index)).getValue();
      String filename="reference-"+index+(index==0?".html":".json");Files.writeString(out.resolve(filename),((IString)value).getValue());
      results.add(Map.of("path",item.get("path").getAsString(),"artifact",filename,"passed",true));index++;
    }
    Files.writeString(out.resolve("reference-results.json"),new GsonBuilder().setPrettyPrinting().create().toJson(results)+"\n");
  }
}
