use std::env;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use dxf::{Drawing, LoadOptions};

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
        .expect("usage: cargo bench --bench profile_load_no_xdata -- <file.dxf> [iterations]");
    let iterations = args
        .get(1)
        .and_then(|value| value.to_str())
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(5);

    let bytes = fs::read(&path)
        .unwrap_or_else(|error| panic!("failed to read '{}': {error}", path.display()));
    println!(
        "loading '{}' {} times with x_data disabled ({:.2} MiB)",
        path.display(),
        iterations,
        bytes.len() as f64 / (1024.0 * 1024.0)
    );

    let start = Instant::now();
    for i in 0..iterations {
        let iter_start = Instant::now();
        let drawing = Drawing::load_from_bytes_with_options(
            bytes.clone(),
            LoadOptions {
                parse_x_data: false,
                parse_arbitrary_text: false,
                parallelize_code_pair_parsing: true,
            },
        )
        .expect("failed to load DXF");
        let entity_count = drawing.entities().count();
        black_box(drawing);
        println!(
            "iteration {}: {:?}, {} entities",
            i + 1,
            iter_start.elapsed(),
            entity_count
        );
    }

    println!("total: {:?}", start.elapsed());
}
