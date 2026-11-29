use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;
use indicatif::{ProgressBar, ProgressStyle};
use splitload_engine::{Engine, EngineError, Job, Options, Phase, SpeedLimit};

#[derive(Parser)]
#[command(
    name = "splitload",
    version,
    about = "fast multi-connection downloader"
)]
struct Args {
    url: String,
    #[arg(short, long, default_value = ".")]
    dir: PathBuf,
    #[arg(short = 'o', long)]
    name: Option<String>,
    #[arg(short = 'n', long, default_value_t = 8)]
    connections: usize,
    #[arg(long, value_parser = parse_size)]
    limit: Option<u64>,
    #[arg(long)]
    sha256: Option<String>,
}

fn parse_size(s: &str) -> Result<u64, String> {
    let s = s.trim().to_ascii_uppercase();
    let (num, mul) = match s.chars().last() {
        Some('K') => (&s[..s.len() - 1], 1024),
        Some('M') => (&s[..s.len() - 1], 1024 * 1024),
        Some('G') => (&s[..s.len() - 1], 1024 * 1024 * 1024),
        _ => (s.as_str(), 1),
    };
    num.parse::<f64>()
        .map(|n| (n * mul as f64) as u64)
        .map_err(|e| e.to_string())
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = Args::parse();
    let engine = match Engine::new() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let opts = Options {
        connections: args.connections.clamp(1, 32),
        speed_limit: args.limit.map(SpeedLimit::new),
        sha256: args.sha256,
        ..Options::default()
    };
    let job = Job {
        url: args.url,
        dir: args.dir,
        file_name: args.name,
    };
    let handle = engine.start(job, opts);

    let pauser = handle.pauser();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            pauser.cancel();
        }
    });

    let bar = ProgressBar::new(0);
    bar.set_style(
        ProgressStyle::with_template(
            "{msg}\n{bar:40.cyan/blue} {bytes}/{total_bytes} {binary_bytes_per_sec} eta {eta} [{prefix}]",
        )
        .unwrap()
        .progress_chars("━━ "),
    );
    bar.enable_steady_tick(Duration::from_millis(120));

    let mut rx = handle.progress.clone();
    let ui = tokio::spawn(async move {
        while rx.changed().await.is_ok() {
            let p = rx.borrow_and_update().clone();
            if let Some(t) = p.total {
                bar.set_length(t);
            }
            bar.set_position(p.downloaded);
            bar.set_prefix(format!("{} conn", p.connections));
            let name = p.file_name.unwrap_or_default();
            bar.set_message(match p.phase {
                Phase::Probing => "probing...".to_string(),
                Phase::Verifying => format!("{name}  verifying sha256..."),
                _ if p.resumed => format!("{name}  (resumed)"),
                _ if !p.resumable => {
                    format!("{name}  (server has no range support, single connection)")
                }
                _ => name,
            });
            if matches!(p.phase, Phase::Done | Phase::Paused | Phase::Failed) {
                break;
            }
        }
        bar.finish_and_clear();
    });

    let result = handle.wait().await;
    let _ = ui.await;

    match result {
        Ok(path) => {
            println!("saved: {}", path.display());
            ExitCode::SUCCESS
        }
        Err(EngineError::Cancelled) => {
            println!("paused. run the same command again to resume.");
            ExitCode::from(130)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
