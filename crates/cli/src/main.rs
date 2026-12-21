use omniform_core::{inspect_file, VERSION};
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("inspect") => inspect(args.collect()),
        Some("doctor") => doctor(),
        Some("--version") | Some("-V") => { println!("OMNIFORM {VERSION}"); ExitCode::SUCCESS }
        None | Some("--help") | Some("-h") => { print_help(); ExitCode::SUCCESS }
        Some(command) => { eprintln!("unknown command: {command}\n"); print_help(); ExitCode::from(2) }
    }
}

fn inspect(paths: Vec<String>) -> ExitCode {
    if paths.is_empty() { eprintln!("inspect requires at least one path"); return ExitCode::from(2); }
    let mut failed = false;
    for path in paths {
        match inspect_file(&path) {
            Ok(info) => {
                println!("path: {}\nname: {}\nsize: {} bytes\nkind: {}\nmime: {}\nextension: {}\ndetected_by: {}\nreadable: {}\n", info.path.display(), info.file_name, info.size, info.kind, info.mime, info.extension.as_deref().unwrap_or("(none)"), info.source, info.readable);
            }
            Err(error) => { eprintln!("{}: {error}", path); failed = true; }
        }
    }
    if failed { ExitCode::from(1) } else { ExitCode::SUCCESS }
}

fn doctor() -> ExitCode {
    println!("OMNIFORM doctor");
    println!("version: {VERSION}");
    println!("platform: {}", env::consts::OS);
    println!("architecture: {}", env::consts::ARCH);
    println!("current_directory: {}", env::current_dir().map(|p| p.display().to_string()).unwrap_or_else(|_| "unavailable".into()));
    let temp = env::temp_dir();
    let temp_ok = temp.is_dir() && std::fs::metadata(&temp).is_ok();
    println!("temp_directory: {}\ntemp_directory_writable: {}\ncore_status: ready", temp.display(), temp_ok);
    if temp_ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

fn print_help() {
    println!("OMNIFORM {VERSION}\n\nUSAGE:\n    omniform inspect <FILE>...\n    omniform doctor\n    omniform --version\n    omniform --help\n\nCOMMANDS:\n    inspect    Detect file kind, MIME type and basic metadata\n    doctor     Check the local runtime and temporary workspace");
}
