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
import io.usethesource.vallang.IValue;
import io.usethesource.vallang.IString;

public class SpacetimeProbe {
  public static void main(String[] args) throws Exception {
    Path root=Path.of(args[0]).toAbsolutePath();
    Path output=root.resolve("experiments/spacetime-ql");
    boolean original=args.length>1 && args[1].equals("original");
    String prefix=original?"original-":"";
    Path origin=Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    if(!origin.toRealPath().equals(root.resolve("references/rascal/target/classes").toRealPath())) throw new IllegalStateException("Unpinned evaluator origin");
    Path project=original?root.getParent().resolve("spacetime"):root.resolve("examples/spacetime-ql/generated/project");
    URIResolverRegistry.getInstance().registerLogical(new ProjectURIResolver(URIUtil.createFileLocation(project),"spacetime"));
    var monitor=new NullRascalMonitor();
    Evaluator eval=ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),new PrintWriter(System.err,true),new PrintWriter(System.err,true),monitor);
    // Later search paths take precedence. Only the adapted run uses generated modules.
    for(Path path:List.of(root.resolve("references/salix-core/src/main/rascal"),root.getParent().resolve("spacetime/src/main/rascal"))) eval.addRascalSearchPath(URIUtil.createFileLocation(path));
    if(!original) eval.addRascalSearchPath(URIUtil.createFileLocation(root.resolve("examples/spacetime-ql/generated/modules")));
    String[][] cases={
      {"import-content","import Content;"},
      {"import-json","import lang::json::IO;"},
      {"import-ql",original?"import spacetime::demo::ql::Env;":"import browser::SpacetimeQL;"},
      {"factory",original?"Content ql=QLSpaceTimeApp();":"Content ql=main();"},
      {"boot","Response boot=ql.callback(get(\"/\"));"},
      {"boot-html","boot.content;"},
      {"init-json","asJSON(ql.callback(get(\"/QL/init\")).val);"}
    };
    List<Map<String,Object>> results=new ArrayList<>();
    for(String[] c:cases){
      Map<String,Object> row=new LinkedHashMap<>();row.put("name",c[0]);row.put("command",c[1]);
      try {
        IValue value=eval.eval(monitor,c[1],URIUtil.correctLocation("test","","/spacetime/"+c[0])).getValue();
        row.put("status","success");
        if(value instanceof IString){
          Path file=output.resolve(prefix+c[0]+(c[0].endsWith("json")?".json":".html"));
          Files.writeString(file,((IString)value).getValue());row.put("artifact",file.getFileName().toString());row.put("characters",((IString)value).getValue().length());
        } else row.put("actual",value==null?"void":value.getType().toString());
      } catch(Throwable error){row.put("status","error");row.put("class",error.getClass().getSimpleName());row.put("message",error.toString());}
      results.add(row);System.err.println(c[0]+": "+row.get("status"));
      if(row.get("status").equals("error"))break;
    }
    Files.writeString(output.resolve(prefix+"reference-results.json"),new GsonBuilder().setPrettyPrinting().create().toJson(results)+"\n");
    Set<String> nativeModules=new HashSet<>();
    var report=JsonParser.parseString(Files.readString(root.resolve("examples/spacetime-ql/generated/dependency-report.json"))).getAsJsonObject();
    for(var module:report.getAsJsonArray("native_modules"))nativeModules.add(module.getAsString());
    Set<String> visited=new TreeSet<>();
    List<String> pending=new ArrayList<>();pending.add(original?"spacetime::demo::ql::Env":"browser::SpacetimeQL");
    for(int i=0;i<pending.size();i++){
      String name=pending.get(i);
      if(nativeModules.contains(name)||!visited.add(name))continue;
      var env=eval.__getHeap().getModule(name);
      if(env==null)throw new IllegalStateException("Module not loaded: "+name);
      pending.addAll(env.getImports());pending.addAll(env.getExtends());
    }
    Files.writeString(output.resolve(prefix+"loaded-closure.json"),new GsonBuilder().setPrettyPrinting().create().toJson(visited)+"\n");

  }
}
