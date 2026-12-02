//! qr_gen — generate a QR code for a URL (or any string) from the command line.

mod qr;
mod render;

use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use qr::{Ecc, QrCode};

const USAGE: &str = "\
Generate a QR code for a URL or any other string.

Usage: qr_gen [OPTIONS] <TEXT>

Arguments:
  <TEXT>  Text to encode, e.g. https://example.com. Use '-' to read stdin.

Options:
  -e, --ecc <LEVEL>    Error correction: L (7%), M (15%), Q (25%), H (30%) [default: M]
  -o, --output <FILE>  Write to FILE instead of the terminal (.svg or .png)
  -s, --scale <N>      Pixels per module for PNG output, 1-64 [default: 8]
      --limits         Print the maximum input size per ECC level and exit
  -h, --help           Print help
  -V, --version        Print version
";

/// Parsed command-line options.
struct Args {
    text: String,
    ecc: Ecc,
    output: Option<PathBuf>,
    scale: usize,
}

enum Command {
    Run(Args),
    Help,
    Version,
    Limits,
}

/// Errors carry the exit code they should produce.
enum CliError {
    Usage(String),   // exit 2
    Failure(String), // exit 1
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(CliError::Usage(msg)) => {
            eprintln!("error: {msg}\n\nRun 'qr_gen --help' for usage.");
            ExitCode::from(2)
        }
        Err(CliError::Failure(msg)) => {
            eprintln!("error: {msg}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), CliError> {
    let args = match parse_args(std::env::args().skip(1))? {
        Command::Help => {
            print!("{USAGE}");
            return Ok(());
        }
        Command::Version => {
            println!("qr_gen {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Command::Limits => {
            println!("Maximum input size (bytes, UTF-8) per ECC level:");
            for ecc in [Ecc::Low, Ecc::Medium, Ecc::Quartile, Ecc::High] {
                println!("  {}: {}", ecc.letter(), qr::max_bytes(ecc));
            }
            return Ok(());
        }
        Command::Run(args) => args,
    };

    // Validation happens here: empty or over-capacity input is rejected with a clear message.
    let code = QrCode::encode(args.text.as_bytes(), args.ecc)
        .map_err(|e| CliError::Failure(e.to_string()))?;

    let summary = format!(
        "QR version {} ({}x{}), ECC {}, mask {}, {} of {} bytes used",
        code.version,
        code.size(),
        code.size(),
        code.ecc.letter(),
        code.mask,
        args.text.len(),
        qr::byte_capacity(code.version, code.ecc),
    );

    match &args.output {
        None => {
            print!("{}", render::to_terminal(&code));
            eprintln!("{summary}");
        }
        Some(path) => {
            let bytes = match extension(path).as_deref() {
                Some("svg") => render::to_svg(&code).into_bytes(),
                Some("png") => render::to_png(&code, args.scale),
                _ => {
                    return Err(CliError::Usage(format!(
                        "unsupported output format for '{}' (use a .svg or .png file name)",
                        path.display()
                    )));
                }
            };
            std::fs::write(path, bytes).map_err(|e| {
                CliError::Failure(format!("cannot write '{}': {e}", path.display()))
            })?;
            eprintln!("{summary}\nwrote {}", path.display());
        }
    }
    io::stdout()
        .flush()
        .map_err(|e| CliError::Failure(e.to_string()))
}

fn extension(path: &std::path::Path) -> Option<String> {
    path.extension()?.to_str().map(str::to_ascii_lowercase)
}

fn parse_args(mut it: impl Iterator<Item = String>) -> Result<Command, CliError> {
    let mut text: Option<String> = None;
    let mut ecc = Ecc::Medium;
    let mut output = None;
    let mut scale = 8;
    let mut only_positional = false;

    while let Some(arg) = it.next() {
        if only_positional || arg == "-" || !arg.starts_with('-') {
            if text.replace(arg).is_some() {
                return Err(CliError::Usage(
                    "expected exactly one TEXT argument (quote it if it contains spaces)".into(),
                ));
            }
            continue;
        }

        // Support both `--flag value` and `--flag=value`.
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        let mut value = |name: &str| -> Result<String, CliError> {
            inline
                .clone()
                .or_else(|| it.next())
                .ok_or_else(|| CliError::Usage(format!("{name} requires a value")))
        };

        match flag.as_str() {
            "--" => only_positional = true,
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--limits" => return Ok(Command::Limits),
            "-e" | "--ecc" => ecc = value("--ecc")?.parse().map_err(CliError::Usage)?,
            "-o" | "--output" => output = Some(PathBuf::from(value("--output")?)),
            "-s" | "--scale" => {
                let v = value("--scale")?;
                scale = v
                    .parse()
                    .ok()
                    .filter(|s| (1..=64).contains(s))
                    .ok_or_else(|| {
                        CliError::Usage(format!("invalid scale '{v}' (expected 1-64)"))
                    })?;
            }
            _ => return Err(CliError::Usage(format!("unknown option '{arg}'"))),
        }
    }

    let text = match text {
        None => return Err(CliError::Usage("missing TEXT argument".into())),
        Some(t) if t == "-" => read_stdin()?,
        Some(t) => t,
    };
    Ok(Command::Run(Args {
        text,
        ecc,
        output,
        scale,
    }))
}

/// Read the text from stdin, dropping one trailing newline (as added by `echo`).
fn read_stdin() -> Result<String, CliError> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        eprintln!("reading text from stdin (end with Ctrl-D)...");
    }
    // Read at most one byte past the largest possible payload (plus a newline) so a huge
    // pipe can't exhaust memory; anything longer fails validation anyway.
    let limit = qr::max_bytes(Ecc::Low) as u64 + 3;
    let mut buf = Vec::new();
    stdin
        .lock()
        .take(limit)
        .read_to_end(&mut buf)
        .map_err(|e| CliError::Failure(format!("cannot read stdin: {e}")))?;
    if buf.len() as u64 == limit {
        return Err(CliError::Failure(format!(
            "stdin input exceeds {} bytes, the most any QR code can hold",
            qr::max_bytes(Ecc::Low)
        )));
    }
    let mut s =
        String::from_utf8(buf).map_err(|_| CliError::Failure("stdin is not valid UTF-8".into()))?;
    if s.ends_with('\n') {
        s.pop();
        if s.ends_with('\r') {
            s.pop();
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, CliError> {
        parse_args(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_options() {
        let Ok(Command::Run(a)) = parse(&["-e", "h", "--output=x.png", "-s", "4", "https://a.b"])
        else {
            panic!("expected Run");
        };
        assert_eq!(a.text, "https://a.b");
        assert_eq!(a.ecc, Ecc::High);
        assert_eq!(a.output, Some(PathBuf::from("x.png")));
        assert_eq!(a.scale, 4);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(matches!(parse(&[]), Err(CliError::Usage(_))));
        assert!(matches!(parse(&["a", "b"]), Err(CliError::Usage(_))));
        assert!(matches!(parse(&["-e", "Z", "a"]), Err(CliError::Usage(_))));
        assert!(matches!(parse(&["-s", "0", "a"]), Err(CliError::Usage(_))));
        assert!(matches!(parse(&["--bogus", "a"]), Err(CliError::Usage(_))));
        assert!(matches!(parse(&["-e"]), Err(CliError::Usage(_))));
    }

    #[test]
    fn double_dash_allows_leading_dash_text() {
        let Ok(Command::Run(a)) = parse(&["--", "-weird"]) else {
            panic!()
        };
        assert_eq!(a.text, "-weird");
    }
}
