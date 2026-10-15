//! Plays `codex`, `claude`, `rad` or `ssh`, or serves prepared sources under its own name.

mod serve;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let program = std::path::Path::new(&args[0])
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string();
    let code = match program.as_str() {
        "codex" | "claude" => gazette_fakes::harness::main(&program, &args[1..]),
        "rad" => gazette_fakes::rad::main(&args[1..]),
        "ssh" => gazette_fakes::host::main(&args[1..]),
        "gazette-fakes" => serve::main(&args[1..]),
        other => {
            eprintln!("gazette-fakes: run as codex, claude, rad or ssh, not {other}");
            2
        }
    };
    std::process::exit(code);
}
