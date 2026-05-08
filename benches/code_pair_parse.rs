use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use criterion::{
    criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion, SamplingMode, Throughput,
};
use dxf::{
    parse_code_pairs_from_bytes_parallel_after_header_with_encoding,
    parse_code_pairs_from_bytes_parallel_after_header_with_min_len,
    parse_code_pairs_from_bytes_with_encoding,
};
use glob::glob;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

struct BenchmarkInput {
    label: String,
    bytes: Vec<u8>,
}

fn benchmark_inputs() -> Vec<BenchmarkInput> {
    let pattern = env::var("DXF_BENCH_GLOB").expect(
        "DXF_BENCH_GLOB is not set. Example: DXF_BENCH_GLOB='C:/path/to/files/*.dxf' cargo bench --bench code_pair_parse",
    );
    let filter = env::var("DXF_BENCH_FILTER").ok();

    let mut inputs = Vec::new();
    for entry in glob(&pattern).expect("DXF_BENCH_GLOB is not a valid glob pattern") {
        let path = entry.expect("failed to resolve DXF benchmark path");
        if !path.is_file() {
            continue;
        }

        let label = benchmark_label(&path);
        if let Some(filter) = &filter {
            if !label.contains(filter) {
                continue;
            }
        }

        let bytes =
            fs::read(&path).unwrap_or_else(|e| panic!("failed to read '{}': {e}", path.display()));
        inputs.push(BenchmarkInput { label, bytes });
    }

    assert!(
        !inputs.is_empty(),
        "DXF_BENCH_GLOB matched no files: {pattern}"
    );

    if benchmark_largest_first() {
        inputs.sort_by(|a, b| {
            b.bytes
                .len()
                .cmp(&a.bytes.len())
                .then_with(|| a.label.cmp(&b.label))
        });
    } else {
        inputs.sort_by(|a, b| a.label.cmp(&b.label));
    }

    if let Some(max_files) = benchmark_max_files() {
        inputs.truncate(max_files);
    }

    inputs
}

fn benchmark_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(String::from)
        .unwrap_or_else(|| PathBuf::from(path).display().to_string())
}

fn benchmark_sample_size() -> usize {
    env::var("DXF_BENCH_SAMPLE_SIZE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10)
}

fn benchmark_measurement_time() -> Duration {
    Duration::from_secs(
        env::var("DXF_BENCH_MEASUREMENT_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5),
    )
}

fn benchmark_warm_up_time() -> Duration {
    Duration::from_secs(
        env::var("DXF_BENCH_WARMUP_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1),
    )
}

fn benchmark_max_files() -> Option<usize> {
    env::var("DXF_BENCH_MAX_FILES")
        .ok()
        .and_then(|s| s.parse().ok())
}

fn benchmark_largest_first() -> bool {
    env::var("DXF_BENCH_LARGEST_FIRST")
        .ok()
        .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true)
}

fn configure_criterion() -> Criterion {
    Criterion::default()
        .sample_size(benchmark_sample_size())
        .measurement_time(benchmark_measurement_time())
        .warm_up_time(benchmark_warm_up_time())
}

fn bench_code_pair_parse(c: &mut Criterion) {
    bench_code_pair_parse_group(
        c,
        "code_pair_parse_from_memory",
        parse_code_pairs_from_bytes_with_encoding,
    );
    bench_code_pair_parse_group(
        c,
        "code_pair_parse_parallel_after_header_from_memory",
        parse_code_pairs_from_bytes_parallel_after_header_with_encoding,
    );
    bench_code_pair_parse_group(
        c,
        "code_pair_parse_parallel_after_header_min_len_256_from_memory",
        parse_code_pairs_parallel_min_len_256,
    );
    bench_code_pair_parse_group(
        c,
        "code_pair_parse_parallel_after_header_min_len_1024_from_memory",
        parse_code_pairs_parallel_min_len_1024,
    );
    bench_code_pair_parse_group(
        c,
        "code_pair_parse_parallel_after_header_min_len_4096_from_memory",
        parse_code_pairs_parallel_min_len_4096,
    );
    bench_code_pair_parse_group(
        c,
        "code_pair_parse_parallel_after_header_min_len_16384_from_memory",
        parse_code_pairs_parallel_min_len_16384,
    );
}

fn bench_code_pair_parse_group(
    c: &mut Criterion,
    group_name: &str,
    parse_fn: fn(Vec<u8>, &'static encoding_rs::Encoding) -> dxf::DxfResult<dxf::CodePairSummary>,
) {
    let inputs = benchmark_inputs();
    let mut group = c.benchmark_group(group_name);
    group.sampling_mode(SamplingMode::Flat);

    for input in &inputs {
        group.throughput(Throughput::Bytes(input.bytes.len() as u64));
        let label = format!(
            "{} ({:.2} MiB)",
            input.label,
            input.bytes.len() as f64 / (1024.0 * 1024.0)
        );
        group.bench_with_input(
            BenchmarkId::from_parameter(label),
            &input.bytes,
            |b, bytes| {
                b.iter_batched(
                    || bytes.clone(),
                    |bytes| {
                        let summary = parse_fn(bytes, encoding_rs::WINDOWS_1252)
                            .expect("failed to parse code pairs for benchmark DXF");
                        criterion::black_box(summary);
                    },
                    BatchSize::SmallInput,
                );
            },
        );
    }

    group.finish();
}

fn parse_code_pairs_parallel_min_len_256(
    bytes: Vec<u8>,
    encoding: &'static encoding_rs::Encoding,
) -> dxf::DxfResult<dxf::CodePairSummary> {
    parse_code_pairs_from_bytes_parallel_after_header_with_min_len(bytes, encoding, 256)
}

fn parse_code_pairs_parallel_min_len_1024(
    bytes: Vec<u8>,
    encoding: &'static encoding_rs::Encoding,
) -> dxf::DxfResult<dxf::CodePairSummary> {
    parse_code_pairs_from_bytes_parallel_after_header_with_min_len(bytes, encoding, 1024)
}

fn parse_code_pairs_parallel_min_len_4096(
    bytes: Vec<u8>,
    encoding: &'static encoding_rs::Encoding,
) -> dxf::DxfResult<dxf::CodePairSummary> {
    parse_code_pairs_from_bytes_parallel_after_header_with_min_len(bytes, encoding, 4096)
}

fn parse_code_pairs_parallel_min_len_16384(
    bytes: Vec<u8>,
    encoding: &'static encoding_rs::Encoding,
) -> dxf::DxfResult<dxf::CodePairSummary> {
    parse_code_pairs_from_bytes_parallel_after_header_with_min_len(bytes, encoding, 16384)
}

criterion_group! {
    name = benches;
    config = configure_criterion();
    targets = bench_code_pair_parse
}
criterion_main!(benches);
