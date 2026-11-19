module spacetime::demo::Demo

// Where the demos are: the one place their location is written. Each demo reads its
// example program from its own folder and saves its session images in `images/` there.

@synopsis{The folder of the demos.}
public loc demos = |project://spacetime/src/main/rascal/spacetime/demo/|;

@synopsis{The folder static files are served from: it holds lang/spacetime/spacetime.css.}
public loc staticRoot = |project://spacetime/src/main/rascal/|;
