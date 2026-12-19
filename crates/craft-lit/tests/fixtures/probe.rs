fn main() {
    let mut args = std::env::args().skip(1);
    assert_eq!(args.next().as_deref(), Some("lex"));
    let text = std::fs::read_to_string(args.next().unwrap()).unwrap();
    assert!(args.next().is_none());
    std::fs::File::create_new("exclusive").unwrap();
    if text.starts_with("panic") {
        panic!("expected")
    }
    if text.starts_with("usage") {
        eprintln!("expected");
        std::process::exit(2)
    }
    if text.starts_with("reject") {
        eprintln!("expected");
        std::process::exit(1)
    }
    assert!(text.starts_with("entity"));
    println!("0..6 Entity");
}
