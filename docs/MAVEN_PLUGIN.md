# Maven plugin

The plugin adds a web application to the build of a JVM Rascal project that uses Salix.
The project keeps its `rascal`, `salix-core`, and `rascal-maven-plugin` configuration.
See [D72](DECISIONS.md#d72-maven-plugin-for-web-applications).

## Install

The plugin is not in a public repository. Install it in the local Maven repository:

```sh
python3 scripts/package.py
python3 scripts/package-maven-plugin.py --install
```

## Use

Add the plugin to `pom.xml`:

```xml
<plugin>
  <groupId>io.github.jbdoderlein</groupId>
  <artifactId>rascal-wasm-maven-plugin</artifactId>
  <version>0.1.24</version>
  <configuration>
    <mainModule>demo::Notes</mainModule>
    <expression>notesWebApp()</expression>
  </configuration>
  <executions>
    <execution>
      <goals><goal>package</goal></goals>
    </execution>
  </executions>
</plugin>
```

`mvn package` then writes a static site to `target/rascal-wasm/`.
[The example project](../maven-plugin/example/) is a complete configuration.

| Option | Meaning | Default |
| --- | --- | --- |
| `mainModule` | Module that declares the application | Required |
| `expression` | Rascal expression that returns the application | Required |
| `staticDirectory` | Directory in the second argument of `webApp` | First source directory |
| `resources` | Project directories that `project://` can read | Source directories |
| `outputDirectory` | Site directory | `target/rascal-wasm` |
| `strict` | Stop the build when the report has a problem | `false` |
| `compiled` | Compile the application. See [Compiled mode](#compiled-mode) | `false` |
| `runtimeCheckout` | Checkout of this repository. Required if `compiled` is `true` | None |
| `skip` | Do not run the plugin | `false` |

Command-line properties use the prefix `rascal-wasm`, for example `-Drascal-wasm.strict=true`.

Open the site on your computer:

```sh
mvn rascal-wasm:serve
```

The short goal name operates when `pom.xml` contains the plugin. Use `-Drascal-wasm.port=PORT` to select a port.
The server does not build the project again after a change. Run `mvn package` again, then reload the page.

To publish the site, copy the directory to a static host. The host must obey these conditions:

- It uses HTTPS or localhost. The site includes a service worker that supplies the isolation headers.
- It sends `Access-Control-Allow-Origin: *`. The application frame has an opaque origin and loads its assets through CORS.
  A server without this header, such as `python3 -m http.server`, cannot show the application.

## Compiled mode

By default, the site contains the interpreter and the Rascal modules, and the browser loads the modules at startup.
With the option `compiled`, the build compiles the application, the libraries, and the grammars to one Wasm file.
The site then contains no Rascal modules and no interpreter. The assets and the project files stay separate files.
See [D71](DECISIONS.md#d71-compiled-salix-application-as-one-wasm-file).

```xml
<configuration>
  <mainModule>demo::Notes</mainModule>
  <expression>notesWebApp()</expression>
  <compiled>true</compiled>
  <runtimeCheckout>/path/to/rascal-wasm</runtimeCheckout>
</configuration>
```

The computer that builds the application must have these items. A user of the site needs only a browser.

- A checkout of this repository at the revision of the plugin. The plugin does not compare the revisions.
  Install the plugin from the same checkout, so that the JavaScript host and the Wasm file agree.
- Rust with Cargo, and the target for Wasm: `rustup target add wasm32-unknown-unknown`.
- A linker for C programs, and a POSIX shell with `realpath`.
- Network access for the first build, because Cargo downloads the dependencies.

The compatibility report runs first, with the same rules as in the interpreter mode.
Then the plugin copies the used modules to `target/rascal-wasm-work/modules/` and calls `scripts/compile-standalone.sh`
of the checkout. The script writes its intermediate files to `target/` of the checkout, or to `CARGO_TARGET_DIR`.
Do not run two Maven builds at the same time with the same directory.

If the compiler rejects a construct, the plugin shows each error with its source location, and the Maven build stops.
There is no site in that case. The plugin does not use the interpreter in place of the compiled application.
Change the module, or set `compiled` to `false`. The option `strict` has no effect on this rule.

## Compatibility report

The plugin starts the JVM Rascal of the project and runs
[a Rascal script](../maven-plugin/src/main/resources/rascal-wasm-check/src/rascalwasm/Check.rsc).
The script parses the modules that the application imports. It does not execute them.

| Problem | Effect |
| --- | --- |
| A module is not in rascal-wasm or in the project dependencies | No application |
| rascal-wasm cannot load a library module | No application |
| A module declares Java functions | No application |
| A block closure has a parameter with a qualified type | No application |
| A module calls a library function that rascal-wasm does not have | Warning |
| A project module contains a `cwd:`, `home:`, or `file:` location | Warning |

A problem does not stop the Maven build, unless `strict` is `true`.
An empty report does not guarantee that the application operates correctly.
The report has rules only for known differences. To add a difference, add a rule function to `check` in the script.

The library information comes from the interpreter. `examples/library_support.rs` imports each library module,
and then looks up each function name in `maven-plugin/library/names.tsv`.
After a change of `stdlib/`, update the names with `--names RASCAL_JAR`.

## Test

```sh
mvn -f maven-plugin/example/pom.xml package
node tests/maven-plugin.cjs
```

The test opens the example in Chromium from a subdirectory, without isolation headers.
It checks a project file, a stylesheet, an input, and an update.

Test the compiled mode without a Rust build:

```sh
node tests/maven-plugin.cjs --compiled-stub
```

This test packages a copy of the example with a stub in place of the compile script.
It checks the arguments of the script, the site, the display of compiler errors, and an incorrect `runtimeCheckout`.
It does not open a browser.

Test the real compiled application in Chromium:

```sh
mvn -f maven-plugin/example/pom.xml package -Drascal-wasm.compiled=true -Drascal-wasm.runtimeCheckout="$PWD"
node tests/maven-plugin.cjs
```
