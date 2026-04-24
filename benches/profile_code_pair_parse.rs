use std::env;
use std::fs;
use std::hint::black_box;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::Instant;

use dxf::parse_code_pairs_with_encoding;

fn main() {
    let path = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .expect("usage: cargo bench --bench profile_code_pair_parse -- <file.dxf> [iterations]");
    let iterations = env::args()
        .nth(2)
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
        let mut cursor = Cursor::new(bytes.as_slice());
        let summary = parse_code_pairs_with_encoding(&mut cursor, encoding_rs::WINDOWS_1252)
            .expect("failed to parse code pairs");
        black_box(summary);
        println!("iteration {}: {:?}", i + 1, iter_start.elapsed());
    }

    println!("total: {:?}", start.elapsed());
}
