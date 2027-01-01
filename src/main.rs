use std::env;
use tokio::sync::mpsc;

mod heron;
mod proxy;
mod art;

#[tokio::main]
async fn main() {
    art::print_banner();

    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: cargo run <target_domain> [language]");
        return;
    }

    let language = args.get(2).cloned().unwrap_or_else(|| "English".to_string());

    let (tx, rx) = mpsc::channel(100);

    tokio::spawn(async move {
        if let Err(e) = heron::heron(rx, language).await {
            eprintln!("Heron error: {}", e);
        }
    });

    proxy::http_p(&args[1], tx).await;
}
