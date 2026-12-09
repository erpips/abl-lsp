use std::process::ExitCode;

use tower_lsp_server::{LspService, Server};
use tracing_subscriber::EnvFilter;

const USAGE: &str = "\
abl-lsp — serveur LSP pour OpenEdge ABL

Usage :
  abl-lsp                  démarre le serveur sur stdin/stdout
  abl-lsp check <fichier>… affiche les diagnostics de syntaxe (code 1 s'il y a des erreurs)
  abl-lsp --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("--stdio") => {
            serve();
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("abl-lsp {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("check") => check(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[tokio::main]
async fn serve() {
    // stdout est réservé au protocole : les journaux vont sur stderr.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_env_filter(EnvFilter::try_from_env("ABL_LSP_LOG").unwrap_or_else(|_| "info".into()))
        .init();

    let (service, socket) = LspService::new(abl_lsp::server::Backend::new);
    Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
        .serve(service)
        .await;
}

fn check(files: &[String]) -> ExitCode {
    use abl_lsp::{analysis::diagnostics, document::Document, line_index::Encoding};
    use tower_lsp_server::ls_types::DiagnosticSeverity;
    let mut errors = 0usize;
    for path in files {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("{path}: {e}");
                errors += 1;
                continue;
            }
        };
        // Beaucoup de sources ABL sont en Latin-1 : on décode avec perte
        // plutôt que d'échouer.
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let doc = Document::new(text, Encoding::Utf8);
        for d in diagnostics::syntax_diagnostics(&doc) {
            let level = if d.severity == Some(DiagnosticSeverity::WARNING) {
                "avertissement"
            } else {
                errors += 1;
                "erreur"
            };
            println!(
                "{path}:{}:{}: {level}: {}",
                d.range.start.line + 1,
                d.range.start.character + 1,
                d.message
            );
        }
    }
    if errors > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
