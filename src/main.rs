use std::env;

mod api;

mod wrapper;
use wrapper::*;
// static CODE: &str = "tqnjjsfc";

/// Usage:
///
///  Configure: `cargo run --release --bin remarkable-sync -- setup <code>`
/// `
/// Push a file: `cargo run --release --bin remarkable-sync -- push <file_path> <remarkable_path>`
///
/// Get a file: `cargo run --release --bin remarkable-sync -- get <remarkable_path> <destination_path>`
///
///
///
///
static USAGE: &str = "Usage:
    Configure: `remarkable-sync setup <code> [--pull <destination_path>]`
    Pull all files: `remarkable-sync sync`
    Push PDF to folder: `remarkable-sync push <pdf_path> <name> [folder_path]`
    Replace PDF: `remarkable-sync replace <remarkable_path> <new_pdf_path>`
    Get a file: `remarkable-sync get <remarkable_path> <destination_path>`
";

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        println!("{}", USAGE);
        return;
    }

    match args[1].as_str() {
        "setup" => {
            if args.len() == 2 {
                setup(&args[2], "").await;
            } else if args.len() == 4 {
                if args[3] == "--pull" {
                    setup(&args[2], &args[4]).await;
                } else {
                    println!("{}", USAGE);
                }
            }
        }
        "sync" => {
            pull_all_files().await;
        }
        "push" => {
            if args.len() == 4 {
                // Push to root folder
                push_pdf(&args[2], &args[3], "").await;
            } else if args.len() == 5 {
                // Push to specific folder
                push_pdf(&args[2], &args[3], &args[4]).await;
            } else {
                println!("{}", USAGE);
            }
        }
        "replace" => {
            if args.len() == 4 {
                replace_pdf(&args[2], &args[3]).await;
            } else {
                println!("{}", USAGE);
            }
        }
        "get" => {
            get(&args[2], &args[3]).await;
        }
        _ => println!("{}", USAGE),
    }
}

// fn main() {}
