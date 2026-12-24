//! `ready`: the FlutterReady command line.

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use flutterready::model::Status;
use flutterready::render::{self, TextOptions, markdown, render_plan, render_text};
use flutterready::rules::catalog;
use flutterready::scan::{ScanOptions, scan};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "ready",
    version,
    about = "Is your Flutter app ready for AGP 9, built-in Kotlin, Swift Package Manager, material_ui and 16 KB pages?"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
    /// Never use colors (also: NO_COLOR=1). Files written with -o never have colors.
    #[arg(long, global = true)]
    no_color: bool,
    /// Plain ASCII output: no Unicode glyphs or arrows (automatic with TERM=dumb).
    #[arg(long, global = true)]
    ascii: bool,
}

#[derive(Copy, Clone, ValueEnum)]
enum Format {
    Text,
    Json,
    Markdown,
}

#[derive(Copy, Clone, ValueEnum, PartialEq)]
enum FailOn {
    Never,
    Warning,
    Blocker,
}

#[derive(clap::Args)]
struct ScanArgs {
    /// Flutter app folder (with pubspec.yaml and pubspec.lock).
    #[arg(default_value = ".")]
    path: PathBuf,
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// Look up newer versions on pub.dev for packages that are not ready.
    #[arg(long)]
    online: bool,
    /// FlutterReady index (index.json path or https URL) used to find fixed versions.
    #[arg(long)]
    index: Option<String>,
    /// Also scan `direct dev` dependencies.
    #[arg(long)]
    include_dev: bool,
    /// Show every package, including pure Dart ones with nothing to report.
    #[arg(long)]
    all: bool,
    /// Show every finding, including ready ones.
    #[arg(long, short)]
    verbose: bool,
    /// Exit with code 1 when a package reaches this level (for CI).
    #[arg(long, value_enum, default_value_t = FailOn::Never)]
    fail_on: FailOn,
    /// Pub cache location (default: $PUB_CACHE or ~/.pub-cache).
    #[arg(long)]
    pub_cache: Option<PathBuf>,
    /// Write the report to a file instead of stdout.
    #[arg(long, short)]
    output: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Scan an app: status per plugin and per migration, then a plan.
    Scan(ScanArgs),
    /// Print only the ordered migration plan.
    Plan(ScanArgs),
    /// Explain a rule id, or list all rules.
    Explain {
        rule: Option<String>,
        /// Print every rule as a Markdown reference.
        #[arg(long)]
        markdown: bool,
    },
    /// Analyse a package published on pub.dev: `ready check camera_android` or `name@1.2.3`.
    Check {
        package: String,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Build the static index of popular plugins.
    Index {
        #[command(subcommand)]
        command: IndexCmd,
    },
    /// Run a real Flutter build and map known errors to rules.
    VerifyBuild {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long, default_value = "android")]
        platform: String,
        #[arg(long, default_value_t = 30)]
        timeout_mins: u64,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Run the MCP server on stdio.
    Mcp,
}

#[derive(Subcommand)]
enum IndexCmd {
    /// Analyse the latest version of the top plugins and write a static site.
    Build {
        /// Number of most downloaded plugins to include.
        #[arg(long, default_value_t = 100)]
        top: usize,
        /// Explicit comma-separated package list instead of --top.
        #[arg(long, value_delimiter = ',')]
        packages: Vec<String>,
        #[arg(long, default_value = "site")]
        out: PathBuf,
        /// Parallel downloads.
        #[arg(long, default_value_t = 4)]
        jobs: usize,
    },
}

/// How the output looks, decided once from the flags, the environment and
/// where the output goes.
#[derive(Clone, Copy)]
struct Look {
    no_color: bool,
    ascii: bool,
}

impl Look {
    fn new(cli: &Cli) -> Look {
        let dumb = std::env::var_os("TERM").is_some_and(|t| t == "dumb");
        if cli.no_color {
            // Also seen by anstream when it decides what to strip.
            anstream::ColorChoice::Never.write_global();
        }
        Look { no_color: cli.no_color, ascii: cli.ascii || dumb }
    }

    /// Text options for stdout, or for a file (always plain) when `to_file`.
    fn options(self, to_file: bool, all: bool, verbose: bool) -> TextOptions {
        let color = !self.no_color
            && !to_file
            && anstream::AutoStream::choice(&std::io::stdout()) != anstream::ColorChoice::Never;
        TextOptions { width: output_width(to_file), color, ascii: self.ascii, all, verbose }
    }
}

/// Terminal width, then `COLUMNS`, then a default; the renderer clamps it.
fn output_width(to_file: bool) -> usize {
    if !to_file && let Some((terminal_size::Width(w), _)) = terminal_size::terminal_size() {
        return usize::from(w);
    }
    std::env::var("COLUMNS")
        .ok()
        .and_then(|c| c.trim().parse::<usize>().ok())
        .filter(|&w| w > 0)
        .unwrap_or(render::DEFAULT_WIDTH)
}

/// Writes rendered output. Styled text goes through anstream, which strips
/// styles for pipes and `NO_COLOR` and translates them for old Windows
/// consoles. A closed pipe (`ready scan | head`) is not an error.
fn emit(output: Option<&PathBuf>, s: &str, styled: bool, look: Look) -> Result<()> {
    if let Some(p) = output {
        return std::fs::write(p, s).with_context(|| format!("cannot write {}", p.display()));
    }
    let stdout = std::io::stdout().lock();
    let result = if styled {
        let choice = if look.no_color { anstream::ColorChoice::Never } else { anstream::ColorChoice::Auto };
        let mut out = anstream::AutoStream::new(stdout, choice);
        out.write_all(s.as_bytes()).and_then(|()| out.flush())
    } else {
        let mut out = stdout;
        out.write_all(s.as_bytes()).and_then(|()| out.flush())
    };
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        r => r.context("cannot write to stdout"),
    }
}

fn run_scan(a: &ScanArgs, plan_only: bool, look: Look) -> Result<ExitCode> {
    let opts = ScanOptions {
        project: a.path.clone(),
        include_dev: a.include_dev,
        online: a.online,
        index: a.index.clone(),
        pub_cache: a.pub_cache.clone(),
        cache_dir: flutterready::pubdev::default_cache_dir(),
    };
    let report = scan(&opts)?;
    let opts = look.options(a.output.is_some(), a.all, a.verbose);
    let (out, styled) = match (a.format, plan_only) {
        (Format::Json, false) => (serde_json::to_string_pretty(&report)? + "\n", false),
        (Format::Json, true) => (serde_json::to_string_pretty(&report.plan)? + "\n", false),
        (Format::Markdown, _) => (markdown(&report), false),
        (Format::Text, false) => (render_text(&report, &opts), true),
        (Format::Text, true) => (render_plan(&report.plan, &opts), true),
    };
    emit(a.output.as_ref(), &out, styled, look)?;
    let worst =
        std::iter::once(&report.app).chain(report.packages.iter()).map(|p| p.worst()).max().unwrap_or(Status::Ready);
    let fail = match a.fail_on {
        FailOn::Never => false,
        FailOn::Warning => worst >= Status::Warning,
        FailOn::Blocker => worst >= Status::Blocker,
    };
    Ok(if fail { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let look = Look::new(&cli);
    match cli.command {
        Cmd::Scan(a) => run_scan(&a, false, look),
        Cmd::Plan(a) => run_scan(&a, true, look),
        Cmd::Explain { markdown: true, .. } => {
            print!("{}", catalog::markdown());
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Explain { rule: None, .. } => {
            for r in catalog::RULES {
                println!("{:<26} {:<8} {:<12} {}", r.id, r.status.label(), r.migration.short(), r.summary);
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Explain { rule: Some(id), .. } => {
            let Some(r) = catalog::find(&id) else { bail!("unknown rule {id:?} (run `ready explain` to list them)") };
            println!(
                "{} · {} · {}\n\n{}\n\nFix: {}\n\nGuide: {}",
                r.id,
                r.migration.title(),
                r.status,
                r.summary,
                r.fix,
                r.docs
            );
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Check { package, format } => {
            let (name, version) = match package.split_once('@') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (package.clone(), None),
            };
            let client = flutterready::pubdev::Client::new(None, flutterready::pubdev::default_cache_dir())?;
            let r = client.analyze_version(&name, version.as_deref())?;
            match format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&r)?),
                _ => {
                    println!("{} {}", r.name, r.version);
                    for m in flutterready::model::Migration::ALL {
                        println!("  {:<28} {}", m.title(), r.status(m));
                    }
                    for f in &r.findings {
                        println!("  {} {}  {}", f.status.label(), f.rule, flutterready::render::sanitize(&f.title));
                        for e in f.evidence.iter().take(3) {
                            let loc = e.line.map(|l| format!("{}:{l}", e.file)).unwrap_or_else(|| e.file.clone());
                            println!(
                                "      {}  {}",
                                flutterready::render::sanitize(&loc),
                                flutterready::render::sanitize(e.snippet.as_deref().unwrap_or(""))
                            );
                        }
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Index { command: IndexCmd::Build { top, packages, out, jobs } } => {
            let client = flutterready::pubdev::Client::new(None, flutterready::pubdev::default_cache_dir())?;
            let names = if packages.is_empty() { flutterready::index::top_plugins(&client, top)? } else { packages };
            if let Some(bad) = names.iter().find(|n| !flutterready::lockfile::is_valid_package_name(n)) {
                bail!("invalid package name {bad:?}");
            }
            eprintln!("Analysing {} packages...", names.len());
            let result = flutterready::index::build(&client, &names, jobs)?;
            flutterready::index::write_site(&result, &out)?;
            eprintln!(
                "Wrote {} packages to {} ({} failed).",
                result.index.packages.len(),
                out.display(),
                result.index.failures.len()
            );
            for f in &result.index.failures {
                eprintln!("  failed: {f}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::VerifyBuild { path, platform, timeout_mins, format } => {
            let Some(p) = flutterready::verify::Platform::parse(&platform) else {
                bail!("--platform must be android or ios")
            };
            let r = flutterready::verify::verify(&path, p, Duration::from_secs(timeout_mins.clamp(1, 600) * 60), None)?;
            match format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&r)?),
                _ => {
                    for l in &r.tail {
                        println!("{l}");
                    }
                    println!(
                        "\n{}: {} ({} s)",
                        if r.success {
                            "BUILD OK"
                        } else if r.timed_out {
                            "TIMED OUT"
                        } else {
                            "BUILD FAILED"
                        },
                        r.command,
                        r.duration_secs
                    );
                    for d in &r.diagnoses {
                        println!("  matches {}: {}   (ready explain {})", d.rule, d.line, d.rule);
                    }
                }
            }
            Ok(if r.success { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
        Cmd::Mcp => {
            flutterready::mcp::serve()?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}
