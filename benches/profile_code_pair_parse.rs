use std::env;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use dxf::parse_code_pairs_from_bytes_with_encoding;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args = env::args_os()
        .skip(1)
        .filter(|arg| arg != "--bench")
        .collect::<Vec<_>>();
    let path = args
        .first()
        .map(PathBuf::from)
        .expect("usage: cargo bench --bench profile_code_pair_parse -- <file.dxf> [iterations]");
    let iterations = args
        .get(1)
        .and_then(|value| value.to_str())
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(5);

    let bytes = fs::read(&path)
        .unwrap_or_else(|error| panic!("failed to read '{}': {error}", path.display()));
    println!(
        "parsing code pairs from '{}' {} times ({:.2} MiB)",
        path.display(),
        iterations,
        bytes.len() as f64 / (1024.0 * 1024.0)
    );

    let start = Instant::now();
    for i in 0..iterations {
        let iter_start = Instant::now();
        let summary =
            parse_code_pairs_from_bytes_with_encoding(bytes.clone(), encoding_rs::WINDOWS_1252)
                .expect("failed to parse code pairs");
        black_box(summary);
        println!("iteration {}: {:?}", i + 1, iter_start.elapsed());
    }

    println!("total: {:?}", start.elapsed());
}
