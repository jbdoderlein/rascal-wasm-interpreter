package io.github.jbdoderlein.rascalwasm;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import java.io.File;
import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.apache.maven.plugin.AbstractMojo;
import org.apache.maven.plugin.MojoExecutionException;
import org.apache.maven.plugins.annotations.Mojo;
import org.apache.maven.plugins.annotations.Parameter;

/** Serve the packaged web application on this computer. Stop the server with Ctrl+C. */
@Mojo(name = "serve")
public class ServeMojo extends AbstractMojo {
  private static final Map<String, String> TYPES = Map.of("html", "text/html; charset=utf-8",
      "js", "text/javascript", "css", "text/css", "wasm", "application/wasm", "svg", "image/svg+xml",
      "json", "application/json", "png", "image/png", "jpg", "image/jpeg");

  @Parameter(defaultValue = "${project.build.directory}/rascal-wasm")
  private File outputDirectory;

  @Parameter(property = "rascal-wasm.port", defaultValue = "8080")
  private int port;

  @Override
  public void execute() throws MojoExecutionException {
    Path root = outputDirectory.toPath().toAbsolutePath().normalize();
    if (!Files.exists(root.resolve("index.html"))) {
      throw new MojoExecutionException("There is no web application in " + root + ". Run mvn package first.");
    }
    ExecutorService threads = Executors.newCachedThreadPool();
    HttpServer server = null;
    try {
      server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), port), 0);
      server.setExecutor(threads);
      server.createContext("/", exchange -> respond(root, exchange));
      server.start();
      getLog().info("Web application: http://localhost:" + server.getAddress().getPort() + "/");
      Thread.currentThread().join();
    } catch (IOException e) {
      throw new MojoExecutionException("Cannot start the server on port " + port + ". " + e.getMessage(), e);
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
    } finally {
      if (server != null) {
        server.stop(0);
      }
      threads.shutdownNow();
    }
  }

  private static void respond(Path root, HttpExchange exchange) throws IOException {
    try {
      String name = exchange.getRequestURI().getPath();
      Path file = root.resolve(name.substring(1) + (name.endsWith("/") ? "index.html" : "")).normalize();
      if (!file.startsWith(root) || !Files.isRegularFile(file)) {
        exchange.sendResponseHeaders(404, -1);
        return;
      }
      String extension = name.endsWith("/") ? "html" : name.substring(name.lastIndexOf('.') + 1);
      var headers = exchange.getResponseHeaders();
      headers.set("Content-Type", TYPES.getOrDefault(extension, "application/octet-stream"));
      headers.set("Cache-Control", "no-cache");
      headers.set("Cross-Origin-Opener-Policy", "same-origin");
      headers.set("Cross-Origin-Embedder-Policy", "require-corp");
      headers.set("Cross-Origin-Resource-Policy", "cross-origin");
      // The application frame has an opaque origin.
      headers.set("Access-Control-Allow-Origin", "*");
      byte[] body = Files.readAllBytes(file);
      exchange.sendResponseHeaders(200, body.length == 0 ? -1 : body.length);
      exchange.getResponseBody().write(body);
    } finally {
      exchange.close();
    }
  }
}
