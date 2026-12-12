use canontree::config::CanonConfig;
use canontree::home::{resolve_home, run_update};
use canontree::init::scaffold_project;
use canontree::mcp::run_stdio;
use canontree::selftest::run_self_tests;
use canontree::server::{build_map, serve};
use clap::{ArgAction, Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "canontree",
    version,
    about = "Turn scoped Markdown business contracts into a CI-verified state graph, stdio MCP server, and interactive screen map.",
    disable_help_flag = true,
    disable_version_flag = true
)]
struct Cli {
    /// Print the installed version and exit
    #[arg(short = 'V', long = "version", action = ArgAction::SetTrue)]
    version: bool,

    /// Print extra diagnostic context on stderr
    #[arg(short = 'v', long = "verbose", global = true, action = ArgAction::SetTrue)]
    verbose: bool,

    /// Show help for canontree or the selected subcommand
    #[arg(long = "help", global = true, action = ArgAction::Help)]
    help: Option<bool>,

    /// Project or multi-repo workspace root directory
    #[arg(long = "root", global = true, default_value = ".")]
    root: PathBuf,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Start the local interactive Tree Map and Step Flow control window on 127.0.0.1 (default)
    Serve {
        /// Port to bind on 127.0.0.1
        #[arg(short = 'p', long = "port", env = "PORT", default_value_t = 5179)]
        port: u16,

        /// Interface address to bind
        #[arg(long = "host", default_value = "127.0.0.1")]
        host: String,

        /// Open the map in the default browser after binding
        #[arg(short = 'o', long = "open")]
        open: bool,
    },
    /// Validate all graph, law, screen-coverage, and owned-code invariants
    Check {
        /// Also enforce Rule 10 owned-code co-change verification against git diff
        #[arg(short = 'd', long = "diff")]
        diff: bool,

        /// Run the built-in 22-case broken-graph self-test suite
        #[arg(short = 's', long = "self-test")]
        self_test: bool,

        /// Emit the full parsed, validated map as JSON on stdout
        #[arg(short = 'j', long = "json")]
        json: bool,
    },
    /// Scaffold a working BUSINESS.md + business/<scope>/*.md + screens/ starter in a directory
    Init,
    /// Run the built-in JSON-RPC 2.0 stdio MCP server for AI coding agents
    Mcp,
    /// Update the active canontree installation in place from GitHub Releases
    Update {
        /// Allow updating to an alpha, beta, or rc prerelease
        #[arg(long = "prerelease")]
        prerelease: bool,
    },
    /// Print the installed version and exit
    Version,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let home = resolve_home(None);

    if cli.version || matches!(cli.command, Some(Commands::Version)) {
        if cli.verbose {
            eprintln!("canontree: active home {}", home.display());
        }
        println!("canontree {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    if cli.verbose {
        eprintln!(
            "canontree {}: home={} root={}",
            env!("CARGO_PKG_VERSION"),
            home.display(),
            cli.root.display()
        );
    }

    match cli.command.unwrap_or(Commands::Serve {
        port: std::env::var("PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5179),
        host: "127.0.0.1".to_string(),
        open: false,
    }) {
        Commands::Serve { port, host, open } => {
            match serve(&cli.root, &host, port, open, cli.verbose) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("canontree: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Check {
            diff,
            self_test,
            json,
        } => {
            let mut failed = false;
            if self_test {
                let results = run_self_tests();
                for r in results.iter().filter(|x| !x.ok) {
                    eprintln!("Self-test failed: {} ({})", r.name, r.details);
                    failed = true;
                }
                if !failed && !json {
                    println!("CanonTree self-test: {} cases pass", results.len());
                }
            }

            let ws = match CanonConfig::load(&cli.root) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("canontree: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let map = match build_map(&ws, diff) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("canontree: {e}");
                    return ExitCode::FAILURE;
                }
            };

            if json {
                println!("{}", serde_json::to_string_pretty(&map).unwrap_or_default());
                if !map.problems.is_empty() || failed {
                    return ExitCode::FAILURE;
                }
                return ExitCode::SUCCESS;
            }

            for p in &map.problems {
                eprintln!("{}:{}: [rule {}] {}", p.file, p.line, p.rule, p.message);
            }
            if !map.problems.is_empty() {
                let s = if map.problems.len() == 1 { "" } else { "s" };
                eprintln!("CanonTree: {} problem{s}", map.problems.len());
                failed = true;
            } else {
                println!(
                    "CanonTree OK: {} states, {} laws, {} screens claimed, every state reachable from {}",
                    map.counts.states, map.counts.laws, map.counts.screens, map.root
                );
            }

            if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Commands::Init => match scaffold_project(&cli.root) {
            Ok(files) => {
                println!(
                    "Initialized CanonTree starter ({} files) in {}",
                    files.len(),
                    cli.root.display()
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("canontree init: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::Mcp => match run_stdio(&cli.root, cli.verbose) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("canontree mcp: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::Update { prerelease } => match run_update(prerelease, cli.verbose) {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("canontree update: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::Version => unreachable!(),
    }
}
