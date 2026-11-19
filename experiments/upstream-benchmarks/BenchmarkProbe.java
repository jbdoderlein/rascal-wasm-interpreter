import java.nio.file.*;
import java.io.*;
import java.util.*;
import com.google.gson.*;
import org.rascalmpl.debug.NullRascalMonitor;
import org.rascalmpl.interpreter.Evaluator;
import org.rascalmpl.shell.ShellEvaluatorFactory;
import org.rascalmpl.uri.URIUtil;
public class BenchmarkProbe {
 public static void main(String[] args)throws Exception{
  Path root=Path.of(args[0]).toAbsolutePath();
  if(!Path.of(Evaluator.class.getProtectionDomain().getCodeSource().getLocation().toURI()).toRealPath().equals(root.resolve("references/rascal/target/classes").toRealPath()))throw new IllegalStateException("Unpinned evaluator");
  JsonObject manifest=JsonParser.parseString(Files.readString(Path.of(args[1]))).getAsJsonObject();var gson=new Gson();var monitor=new NullRascalMonitor();
  int warmups=manifest.get("warmups").getAsInt(),samples=manifest.get("samples").getAsInt();
  for(var entry:manifest.getAsJsonArray("cases")){
   var test=entry.getAsJsonObject();String name=test.get("name").getAsString();if(args.length>2&&!name.equals(args[2]))continue;
   var evaluator=ShellEvaluatorFactory.getBasicEvaluator(Reader.nullReader(),new PrintWriter(System.err,true),new PrintWriter(System.err,true),monitor);
   evaluator.addRascalSearchPath(URIUtil.createFileLocation(root.resolve("experiments/upstream-benchmarks/build/modules")));
   String diagnostic=null,actual=null;var timings=new ArrayList<Double>();long setup=System.nanoTime();double setupMs=0;
   try{
    evaluator.eval(monitor,"import "+test.get("module").getAsString()+";",URIUtil.correctLocation("benchmark","","/setup"));setupMs=(System.nanoTime()-setup)/1e6;
    boolean coverage=test.get("category").getAsString().equals("coverage-only");
    for(int i=0;i<1+(coverage?0:warmups+samples);i++){
     long start=System.nanoTime();var result=evaluator.eval(monitor,test.get("command").getAsString(),URIUtil.correctLocation("benchmark","","/run"));double elapsed=(System.nanoTime()-start)/1e6;
     actual=result.getValue()==null?"void":result.getValue().toString();if(!actual.equals(test.get("expected").getAsString()))break;if(i>warmups)timings.add(elapsed);
    }
   }catch(Exception error){diagnostic=error.getClass().getSimpleName()+": "+error.getMessage();if(setupMs==0)setupMs=(System.nanoTime()-setup)/1e6;}
   var row=new LinkedHashMap<String,Object>();row.put("name",name);row.put("status",diagnostic!=null?"diagnostic":!Objects.equals(actual,test.get("expected").getAsString())?"wrong-result":"ok");row.put("category",test.get("category").getAsString());row.put("batch",test.get("batch").getAsInt());row.put("setupMs",setupMs);row.put("actual",actual);row.put("diagnostic",diagnostic);row.put("samplesMs",timings);System.out.println(gson.toJson(row));System.out.flush();
  }
 }
}
