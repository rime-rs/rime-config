//! In-process raw YAML parse and destruction timings for the native A/B.

use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [file, iterations] = args.as_slice() else {
        return Err("usage: parse_bench FILE ITERATIONS".into());
    };
    let iterations: usize = iterations.parse()?;
    if iterations == 0 {
        return Err("iterations must be positive".into());
    }
    let text = fs::read_to_string(file)?;
    for _ in 0..10 {
        drop(black_box(rime_config::parse_yaml(black_box(&text))?));
    }
    let mut times = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        drop(black_box(rime_config::parse_yaml(black_box(&text))?));
        times.push(start.elapsed().as_nanos() as u64);
    }
    println!("{}", serde_json::to_string(&times)?);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
