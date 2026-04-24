use std::env;
use std::fs;
use std::hint::black_box;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::Instant;

use dxf::{Drawing, LoadOptions};

fn main() {
    let path = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .expect("usage: cargo bench --bench profile_load_no_xdata -- <file.dxf> [iterations]");
    let iterations = env::args()
        .nth(2)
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
        let mut cursor = Cursor::new(bytes.as_slice());
        let drawing = Drawing::load_with_options(
            &mut cursor,
            LoadOptions {
                parse_x_data: false,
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
