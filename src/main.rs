#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-findex — file index inspector CLI.
//!
//! Usage:
//!   sigmaos-findex status           # backend + db freshness
//!   sigmaos-findex find <pattern>   # locate backend
//!   sigmaos-findex update           # updatedb plan (dry-run)

use file_indexing as lib;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: sigmaos-findex <status|find|update> [args]");
        return ExitCode::from(2);
    }
    match args[1].as_str() {
        "status" => {
            let b = lib::detect_backend();
            println!(
                "backend: {}",
                match b {
                    lib::Backend::Mlocate => "mlocate",
                    lib::Backend::Plocate => "plocate",
                    lib::Backend::None => "none",
                }
            );
            let mut found = false;
            for p in lib::db_paths(b) {
                match lib::db_age_secs(std::path::Path::new(p)) {
                    Some(age) => {
                        println!("db: {p} ({age}s old)");
                        found = true;
                    }
                    None => println!("db: {p} (missing)"),
                }
            }
            if !found && b == lib::Backend::None {
                println!("no locate database configured");
            }
            ExitCode::SUCCESS
        }
        "find" => {
            let Some(pat) = args.get(2) else {
                eprintln!("usage: sigmaos-findex find <pattern>");
                return ExitCode::from(2);
            };
            match lib::locate(pat) {
                Ok(out) => {
                    print!("{out}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        "update" => {
            let argv = lib::updatedb_argv();
            println!("# plan: {}", argv.join(" "));
            println!("# run manually or via sigmaos-findex update --yes");
            if args.iter().any(|a| a == "--yes") {
                match std::process::Command::new(&argv[0])
                    .args(&argv[1..])
                    .status()
                {
                    Ok(s) if s.success() => ExitCode::SUCCESS,
                    _ => ExitCode::FAILURE,
                }
            } else {
                ExitCode::SUCCESS
            }
        }
        _ => {
            eprintln!("usage: sigmaos-findex <status|find|update> [args]");
            ExitCode::from(2)
        }
    }
}
