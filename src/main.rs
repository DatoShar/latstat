use latstat::{read_samples, summarize, DEFAULT_LIMIT};
use std::env;
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "Usage: latstat [--json] [--p95-max MS] [FILE|-]\n\
Read unsigned integer millisecond values, one per line.\n\
No FILE or '-' reads standard input. Blank lines and # comments are ignored.\n\
Exit codes: 0 success, 1 p95 above threshold, 2 invalid input or I/O error.";

#[derive(Debug, Default)]
struct Options {
    input: Option<PathBuf>,
    json: bool,
    p95_max: Option<u64>,
}

enum Command {
    Help,
    Run(Options),
}

fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut opts = Options::default();
    let mut positional_only = false;
    while let Some(arg) = args.next() {
        if !positional_only && arg == "--" {
            positional_only = true;
        } else if !positional_only && (arg == "--help" || arg == "-h") {
            return Ok(Command::Help);
        } else if !positional_only && arg == "--json" {
            opts.json = true;
        } else if !positional_only && arg == "--p95-max" {
            if opts.p95_max.is_some() {
                return Err("--p95-max may only be supplied once".into());
            }
            let value = args.next().ok_or("--p95-max requires milliseconds")?;
            if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err("--p95-max requires an unsigned integer".into());
            }
            opts.p95_max = Some(
                value.parse().map_err(|_| "--p95-max is out of range")?
            );
        } else if !positional_only && arg.starts_with('-') && arg != "-" {
            return Err(format!("unknown option: {arg}"));
        } else if opts.input.is_some() {
            return Err("expected at most one input file".into());
        } else {
            opts.input = Some(PathBuf::from(arg));
        }
    }
    Ok(Command::Run(opts))
}

fn run() -> Result<u8, Box<dyn std::error::Error>> {
    let mut out = io::stdout().lock();
    let opts = match parse(env::args().skip(1))? {
        Command::Help => {
            writeln!(out, "{HELP}")?;
            return Ok(0);
        }
        Command::Run(opts) => opts,
    };

    let mut samples = match opts.input.as_deref() {
        Some(path) if path != std::path::Path::new("-") => {
            let file = File::open(path)?;
            read_samples(BufReader::new(file), DEFAULT_LIMIT)?
        }
        _ => read_samples(io::stdin().lock(), DEFAULT_LIMIT)?,
    };
    let report = summarize(&mut samples)?;
    if opts.json {
        writeln!(out, "{}", report.to_json())?;
    } else {
        writeln!(out, "Samples: {}\nMin:     {} ms\nMean:    {:.3} ms\nMax:     {} ms",
            report.count, report.min, report.mean, report.max)?;
        writeln!(out, "p50:     {} ms\np90:     {} ms\np95:     {} ms\np99:     {} ms",
            report.p50, report.p90, report.p95, report.p99)?;
    }
    out.flush()?;
    if let Some(limit) = opts.p95_max {
        if report.p95 > limit {
            eprintln!("latstat: p95 ({} ms) exceeds limit ({limit} ms)", report.p95);
            return Ok(1);
        }
    }
    Ok(0)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("latstat: {error}");
            ExitCode::from(2)
        }
    }
}
