use craft_lit::{Tool, run};
use std::{env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let Some((name, path)) = args
        .get(1)
        .and_then(|s| s.split_once('='))
        .filter(|_| args[0] == "--tool" && args.len() >= 3)
    else {
        eprintln!("usage: craft-lit --tool NAME[:ACTION]=EXECUTABLE FIXTURE...");
        return ExitCode::from(2);
    };
    let mut files = args[2..].to_vec();
    files.sort();
    let mut code = ExitCode::SUCCESS;
    for file in files {
        match fs::read_to_string(&file)
            .map_err(|e| e.to_string())
            .and_then(|text| run(name, Tool::External(Path::new(path)), &text))
        {
            Ok(()) => println!("PASS {file}"),
            Err(message) => {
                eprintln!("FAIL {file}: {message}");
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}
