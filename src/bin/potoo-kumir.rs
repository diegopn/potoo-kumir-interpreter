use std::io::{self, Write};

use potoo_kumir_interpreter::reference::{Host, Interpreter, Profile, parse};

struct CliHost {
    output: io::BufWriter<io::Stdout>,
}

impl CliHost {
    fn new() -> Self {
        Self {
            output: io::BufWriter::new(io::stdout()),
        }
    }

    fn flush_output(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}

impl Host for CliHost {
    fn input(&mut self) -> Result<String, String> {
        self.output.flush().map_err(|error| error.to_string())?;
        let mut line = String::new();
        io::stdin()
            .read_line(&mut line)
            .map_err(|error| error.to_string())?;
        Ok(line.trim_end_matches(['\r', '\n']).to_owned())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.output
            .write_all(text.as_bytes())
            .map_err(|error| error.to_string())
    }

    fn pause(&mut self) -> Result<(), String> {
        Err("pause is unavailable in the command-line host".to_owned())
    }

    fn wait_millis(&mut self, millis: i32) -> Result<(), String> {
        let millis =
            u64::try_from(millis).map_err(|_| "wait duration must be nonnegative".to_owned())?;
        std::thread::sleep(std::time::Duration::from_millis(millis));
        Ok(())
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut profile = Profile::Classic;
    let mut path = None;
    while let Some(argument) = args.next() {
        if argument == "--profile" {
            let value = args
                .next()
                .ok_or_else(|| "`--profile` requires classic or high-grade".to_owned())?;
            profile = Profile::parse(&value)?;
        } else if let Some(value) = argument.strip_prefix("--profile=") {
            profile = Profile::parse(value)?;
        } else if argument == "--help" || argument == "-h" {
            println!("usage: potoo-kumir [--profile classic|high-grade] <source-file>");
            return Ok(());
        } else if path.replace(argument).is_some() {
            return Err("only one source file can be provided".to_owned());
        }
    }
    let path = path.ok_or_else(|| {
        "usage: potoo-kumir [--profile classic|high-grade] <source-file>".to_owned()
    })?;
    let source = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse(&source, profile).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let mut interpreter = Interpreter::new(CliHost::new());
    let execution = interpreter.run(&program);
    let output = interpreter.into_host().flush_output();
    match (execution, output) {
        (Ok(_), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(error.to_string()),
        (Ok(_), Err(error)) => Err(error.to_string()),
        (Err(runtime), Err(output)) => Err(format!("{runtime}; failed to flush output: {output}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{CliHost, Host};

    #[test]
    fn system_services_do_not_silently_skip_pause_or_accept_negative_waits() {
        let mut host = CliHost::new();
        assert!(host.pause().unwrap_err().contains("unavailable"));
        assert!(host.wait_millis(-1).is_err());
        assert!(host.wait_millis(0).is_ok());
        assert!(host.time_millis().is_err());
        assert!(host.random_number(0.0, 1.0).is_err());
    }
}
