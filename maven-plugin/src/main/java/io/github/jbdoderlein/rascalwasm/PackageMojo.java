package io.github.jbdoderlein.rascalwasm;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.net.URISyntaxException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.function.Predicate;
import java.util.jar.Manifest;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.apache.maven.artifact.Artifact;
import org.apache.maven.plugin.AbstractMojo;
import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugin.MojoFailureException;
import org.apache.maven.plugins.annotations.LifecyclePhase;
import org.apache.maven.plugins.annotations.Mojo;
import org.apache.maven.plugins.annotations.Parameter;
import org.apache.maven.plugins.annotations.ResolutionScope;
import org.apache.maven.project.MavenProject;

/** Report features that rascal-wasm does not support, then write a static web application. */
@Mojo(name = "package", defaultPhase = LifecyclePhase.PACKAGE,
      requiresDependencyResolution = ResolutionScope.COMPILE_PLUS_RUNTIME, threadSafe = true)
public class PackageMojo extends AbstractMojo {
  private static final String COMPILE_SCRIPT = "scripts/compile-standalone.sh";

  @Parameter(defaultValue = "${project}", readonly = true, required = true)
  private MavenProject project;

  /** The module that declares the web application. */
  @Parameter(property = "rascal-wasm.mainModule", required = true)
  private String mainModule;

  /** The Rascal expression that returns the web application, such as {@code counterWebApp()}. */
  @Parameter(property = "rascal-wasm.expression", required = true)
  private String expression;

  @Parameter(defaultValue = "${project.build.directory}/rascal-wasm")
  private File outputDirectory;

  /** The directory of the static files, as in the second argument of {@code webApp}. Default: the first source directory. */
  @Parameter
  private File staticDirectory;

  /** Project directories that the application reads through {@code project://}. Default: the source directories. */
  @Parameter
  private List<String> resources;

  /** Stop the build for each unsupported feature. */
  @Parameter(property = "rascal-wasm.strict", defaultValue = "false")
  private boolean strict;

  /** Compile the application to one Wasm file. The build does not use the interpreter. */
  @Parameter(property = "rascal-wasm.compiled", defaultValue = "false")
  private boolean compiled;

  /** A checkout of the rascal-wasm repository at the revision of the plugin. Required if {@code compiled} is true. */
  @Parameter(property = "rascal-wasm.runtimeCheckout")
  private File runtimeCheckout;

  @Parameter(property = "rascal-wasm.skip", defaultValue = "false")
  private boolean skip;

  private Path base;
  private Path work;

  @Override
  public void execute() throws MojoExecutionException, MojoFailureException {
    if (skip) {
      return;
    }
    base = project.getBasedir().toPath();
    work = Path.of(project.getBuild().getDirectory(), "rascal-wasm-work");
    try {
      run();
    } catch (IOException | URISyntaxException e) {
      throw new MojoExecutionException("Cannot package the web application. " + e.getMessage(), e);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
      throw new MojoExecutionException("The Rascal check was interrupted.", e);
    }
  }

  private void run() throws IOException, URISyntaxException, InterruptedException, MojoExecutionException, MojoFailureException {
    if (compiled) {
      checkCheckout();
    }
    delete(work);
    delete(outputDirectory.toPath());
    copyFromPlugin("rascal-wasm-check", work.resolve("rascal-wasm-check"));
    copyFromPlugin("support.tsv", work.resolve("support.tsv"));

    Manifest manifest = readManifest(base.resolve("META-INF/RASCAL.MF"));
    List<Path> projectRoots = sourceRoots(base, manifest, "src/main/rascal");
    if (projectRoots.isEmpty()) {
      throw new MojoExecutionException("The project has no Rascal source directory. Check Source in META-INF/RASCAL.MF.");
    }
    File rascal = null;
    List<Path> libraryRoots = new ArrayList<>();
    for (Artifact artifact : project.getArtifacts()) {
      if (artifact.getGroupId().equals("org.rascalmpl") && artifact.getArtifactId().equals("rascal")) {
        rascal = artifact.getFile();
      } else if (artifact.getFile() != null && artifact.getFile().getName().endsWith(".jar")) {
        libraryRoots.addAll(extractLibrary(artifact));
      }
    }
    if (rascal == null) {
      throw new MojoExecutionException("Add org.rascalmpl:rascal to the project dependencies.");
    }

    List<Path> roots = new ArrayList<>(projectRoots);
    roots.addAll(libraryRoots);
    List<String[]> report = check(rascal, roots, projectRoots.size());
    int problems = 0;
    int blocking = 0;
    for (String[] row : report) {
      if (row[0].equals("module")) {
        continue;
      }
      problems++;
      blocking += row[0].equals("blocks") ? 1 : 0;
      String place = row[1].isEmpty() ? "" : display(Path.of(row[1])) + ":" + row[2] + " ";
      getLog().warn(place + row[3]);
    }
    if (strict && problems > 0) {
      throw new MojoFailureException("rascal-wasm does not support " + problems + " of the used features.");
    }
    if (blocking > 0) {
      getLog().warn("The web application was not created. Problems that prevent startup: " + blocking);
      return;
    }
    if (compiled) {
      compile(report);
    }
    export(manifest, projectRoots, libraryRoots, report);
    getLog().info("Web application: " + base.relativize(outputDirectory.toPath().toAbsolutePath()));
  }

  /** Run the Rascal script on the JVM. The script writes one tab-separated row for each module and problem. */
  private List<String[]> check(File rascal, List<Path> roots, int projectRoots)
      throws IOException, InterruptedException, MojoExecutionException {
    Path report = work.resolve("report.tsv");
    Path log = work.resolve("check.log");
    List<String> command = new ArrayList<>(List.of(
        Path.of(System.getProperty("java.home"), "bin", "java").toString(), "-cp", rascal.getPath(),
        "org.rascalmpl.shell.RascalShell", "rascalwasm::Check",
        work.resolve("support.tsv").toString(), report.toString(), mainModule, String.valueOf(projectRoots)));
    roots.forEach(root -> command.add(root.toString()));
    Process process = new ProcessBuilder(command).directory(work.resolve("rascal-wasm-check").toFile())
        .redirectErrorStream(true).redirectOutput(log.toFile()).start();
    process.getOutputStream().close();
    int status = process.waitFor();
    if (status != 0 || !Files.exists(report)) {
      throw new MojoExecutionException("The Rascal check did not finish. See " + base.relativize(log));
    }
    return Files.readAllLines(report).stream().filter(line -> !line.isEmpty())
        .map(line -> line.split("\t", 4)).collect(Collectors.toList());
  }

  private void checkCheckout() throws MojoExecutionException {
    if (runtimeCheckout == null) {
      throw new MojoExecutionException("The compiled mode requires runtimeCheckout. "
          + "Give the directory of a checkout of the rascal-wasm repository.");
    }
    for (String name : List.of("Cargo.toml", "src/compiler", COMPILE_SCRIPT)) {
      if (!Files.exists(runtimeCheckout.toPath().resolve(name))) {
        throw new MojoExecutionException("runtimeCheckout is not a checkout of the rascal-wasm repository with the compiler: "
            + runtimeCheckout + " does not contain " + name + ".");
      }
    }
  }

  /** Compile the used modules to {@code application.wasm} in the work directory. */
  private void compile(List<String[]> report) throws IOException, InterruptedException, MojoFailureException {
    Path modules = work.resolve("modules");
    copyModules(report, modules);
    Path log = work.resolve("compile.log");
    List<String> command = List.of(runtimeCheckout.toPath().resolve(COMPILE_SCRIPT).toString(),
        "--application", expression(), "-Os", work.resolve("application.wasm").toString(),
        modulePath(modules, mainModule).toString(), modules.toString());
    getLog().info("Compiling the web application. The first build can take several minutes.");
    int status;
    // Builds in one checkout use the same intermediate files.
    synchronized (PackageMojo.class) {
      Process process = new ProcessBuilder(command).redirectOutput(ProcessBuilder.Redirect.DISCARD)
          .redirectError(log.toFile()).start();
      process.getOutputStream().close();
      status = process.waitFor();
    }
    if (status != 0) {
      for (String line : Files.readAllLines(log)) {
        getLog().error(originalPlaces(line, report, modules));
      }
      throw new MojoFailureException("The compiler did not make the web application. Exit status: " + status);
    }
  }

  /** Replace the location of each copied module with the path of its source file. */
  private String originalPlaces(String line, List<String[]> report, Path modules) {
    for (String[] row : report) {
      if (row[0].equals("module")) {
        line = line.replace(modulePath(modules, row[1]).toUri().toString(), display(Path.of(row[2])));
      }
    }
    return line;
  }

  private static void copyModules(List<String[]> report, Path target) throws IOException {
    for (String[] row : report) {
      if (row[0].equals("module")) {
        copyFile(Path.of(row[2]), modulePath(target, row[1]));
      }
    }
  }

  private static Path modulePath(Path root, String module) {
    return root.resolve(module.replace("::", "/") + ".rsc");
  }

  /** The text that the page evaluates. The compiled file accepts only the text that it was compiled with. */
  private String expression() {
    String text = expression.trim();
    return compiled || text.endsWith(";") ? text : text + ";";
  }

  private void export(Manifest manifest, List<Path> projectRoots, List<Path> libraryRoots, List<String[]> report)
      throws IOException, URISyntaxException {
    Path output = outputDirectory.toPath();
    copyFromPlugin("runtime", output.resolve("runtime"));
    for (String name : List.of("isolation.js", "isolation-worker.js")) {
      copyFromPlugin("web/" + name, output.resolve(name));
    }
    if (compiled) {
      copyFile(work.resolve("application.wasm"), output.resolve("runtime/rascal_wasm_interpreter.wasm"));
    } else {
      copyModules(report, output.resolve("src"));
    }
    Path assets = output.resolve("assets");
    Files.createDirectories(assets);
    for (Path root : libraryRoots) {
      // A library directory can contain another root, such as src/main/rascal. Copy each file once.
      copyTree(root, assets, file -> isAsset(file) && libraryRoots.stream()
          .noneMatch(other -> !other.equals(root) && other.startsWith(root) && root.resolve(file).startsWith(other)));
    }
    copyTree(staticDirectory == null ? projectRoots.get(0) : staticDirectory.toPath(), assets, PackageMojo::isAsset);
    List<Path> directories = resources == null ? projectRoots
        : resources.stream().map(base::resolve).collect(Collectors.toList());
    for (Path directory : directories) {
      copyTree(directory, output.resolve("project").resolve(base.relativize(directory).toString()), PackageMojo::isAsset);
    }

    String name = manifest.getMainAttributes().getValue("Project-Name");
    String page = read("web/index.html")
        .replace("@LOADER@", read("runtime/logo-loader.html"))
        .replace("@TITLE@", escapeHtml(project.getName()))
        .replace("@PROJECT@", quote(name == null ? project.getArtifactId() : name.trim()))
        .replace("@MODULES@", compiled ? ""
            : "    entryModule: " + quote(mainModule) + ",\n    moduleRoots: ['./src/'],\n")
        .replace("@EXPRESSION@", quote(expression()));
    Files.writeString(output.resolve("index.html"), page);
  }

  private List<Path> extractLibrary(Artifact artifact) throws IOException {
    Path target = work.resolve("libraries").resolve(artifact.getArtifactId());
    try (FileSystem jar = FileSystems.newFileSystem(artifact.getFile().toPath(), (ClassLoader) null)) {
      Path root = jar.getPath("/");
      try (Stream<Path> files = Files.walk(root)) {
        if (files.noneMatch(file -> file.toString().endsWith(".rsc"))) {
          return List.of();
        }
      }
      copyTree(root, target, file -> !file.startsWith("docs") && (isAsset(file) || file.toString().endsWith(".rsc")
          || file.toString().equals("META-INF/RASCAL.MF")));
    }
    // A Rascal JAR has its modules in the root, in the source directory of its manifest, or in both.
    List<Path> roots = sourceRoots(target, readManifest(target.resolve("META-INF/RASCAL.MF")), "src/main/rascal");
    roots.add(target);
    return roots;
  }

  private static List<Path> sourceRoots(Path directory, Manifest manifest, String fallback) {
    String source = manifest.getMainAttributes().getValue("Source");
    return Stream.of((source == null || source.isBlank() ? fallback : source).split(","))
        .map(name -> directory.resolve(name.trim()).normalize()).filter(Files::isDirectory)
        .collect(Collectors.toCollection(ArrayList::new));
  }

  private static Manifest readManifest(Path file) throws IOException {
    if (!Files.exists(file)) {
      return new Manifest();
    }
    try (InputStream input = Files.newInputStream(file)) {
      return new Manifest(input);
    }
  }

  private static boolean isAsset(Path file) {
    String name = file.toString();
    return !name.startsWith("META-INF") && Stream.of(".rsc", ".java", ".class", ".tpl").noneMatch(name::endsWith);
  }

  private String display(Path file) {
    Path libraries = work.resolve("libraries");
    return (file.startsWith(libraries) ? libraries : base).relativize(file).toString();
  }

  /** Copy one file or directory of the plugin JAR. */
  private static void copyFromPlugin(String name, Path target) throws IOException, URISyntaxException {
    URI jar = URI.create("jar:" + PackageMojo.class.getProtectionDomain().getCodeSource().getLocation().toURI());
    synchronized (PackageMojo.class) {
      try (FileSystem files = FileSystems.newFileSystem(jar, java.util.Map.of())) {
        Path source = files.getPath("/" + name);
        if (Files.isDirectory(source)) {
          copyTree(source, target, file -> true);
        } else {
          copyFile(source, target);
        }
      }
    }
  }

  private static String read(String name) throws IOException {
    try (InputStream input = PackageMojo.class.getResourceAsStream("/" + name)) {
      return new String(input.readAllBytes(), StandardCharsets.UTF_8);
    }
  }

  /** Copy the selected files. The filter receives paths relative to the source directory. */
  private static void copyTree(Path source, Path target, Predicate<Path> filter) throws IOException {
    if (!Files.isDirectory(source)) {
      throw new IOException("The directory " + source + " does not exist.");
    }
    List<Path> selected;
    try (Stream<Path> files = Files.walk(source)) {
      selected = files.filter(Files::isRegularFile).filter(file -> filter.test(source.relativize(file)))
          .collect(Collectors.toList());
    }
    for (Path file : selected) {
      Path destination = target.resolve(source.relativize(file).toString()).normalize();
      if (!destination.startsWith(target)) {
        throw new IOException("The path " + file + " is outside its archive.");
      }
      copyFile(file, destination);
    }
  }

  private static void copyFile(Path source, Path target) throws IOException {
    Files.createDirectories(target.getParent());
    Files.copy(source, target, StandardCopyOption.REPLACE_EXISTING);
  }

  private static void delete(Path directory) throws IOException {
    if (Files.exists(directory)) {
      try (Stream<Path> files = Files.walk(directory)) {
        for (Path file : files.sorted(Comparator.reverseOrder()).collect(Collectors.toList())) {
          Files.delete(file);
        }
      }
    }
  }

  private static String escapeHtml(String text) {
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
  }

  /** Write a JavaScript string that is also safe in an HTML script element. */
  private static String quote(String text) {
    return '"' + text.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n").replace("\r", "\\r")
        .replace("<", "\\u003c") + '"';
  }
}
