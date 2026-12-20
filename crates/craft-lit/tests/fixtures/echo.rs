// Report argv and every file in the working directory, sorted by relative path.
include!("echo_core.rs");

fn walk(dir: &std::path::Path, prefix: &str, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{prefix}{}", entry.file_name().to_str().unwrap());
        if entry.file_type().unwrap().is_dir() {
            walk(&entry.path(), &format!("{name}/"), out);
        } else {
            out.push((name, std::fs::read_to_string(entry.path()).unwrap()));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Vec::new();
    walk(std::path::Path::new("."), "", &mut files);
    files.sort();
    let Some((status, stdout, stderr)) = render(&args, &files) else {
        std::process::abort()
    };
    print!("{stdout}");
    eprint!("{stderr}");
    std::process::exit(status)
}
