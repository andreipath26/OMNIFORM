fn main() -> std::process::ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("--version") | Some("-V") => println!("OMNIFORM {}", omniform_core::VERSION),
        None | Some("--help") | Some("-h") => println!("OMNIFORM foundation\nUsage: omniform --version | --help\nConversion is not implemented yet."),
        Some(arg) => {
            eprintln!("Unsupported argument: {arg}");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
