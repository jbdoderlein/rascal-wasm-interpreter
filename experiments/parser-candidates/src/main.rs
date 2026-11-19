fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(
        args.len(),
        3,
        "Usage: parser-candidate-probes <earlgrey|omnitool> <case>"
    );
    match parser_candidate_probes::run(&args[1], &args[2]) {
        Ok(trees) => {
            println!("trees={}", trees.len());
            for tree in trees {
                println!("{tree}");
            }
        }
        Err(error) => println!("rejected: {error}"),
    }
}
