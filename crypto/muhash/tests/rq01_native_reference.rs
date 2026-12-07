//! Isolated RQ-01 research measurement. Not a consensus test or an approved new commitment.
use kaspa_muhash::MuHash;
use std::{fs, time::Instant};

const RECORD: usize = 95;
const PAIRS: usize = 2048;
const R10K: &str = "edebc9e69715bff5bd381bcb191b75c3c557ba6dcc89b6fe69dd82e172468fd5";
const R200K: &str = "fdbcb6f62d832f0715fe09c9141d49bf732dc43657e761968f48b9472df7156a";

#[test]
#[ignore = "isolated research benchmark, requires generated fixture"]
fn rq01_same_workload() {
    let data = fs::read(std::env::var_os("RQ01_DATA").expect("generated RQ01_DATA")).unwrap();
    assert_eq!(data.len(), (1_000_000 + PAIRS) * RECORD);
    let records: Vec<_> = data.chunks_exact(RECORD).collect();
    for (n, batch, reps) in [(10_000, 1, 3), (10_000, 32, 3), (200_000, 32, 3), (200_000, 128, 3), (1_000_000, 32, 1)] {
        let mut initial = records[..n].to_vec();
        initial.sort_unstable();
        for rep in 0..reps {
            let start = Instant::now();
            let mut acc = MuHash::new();
            for r in &initial {
                acc.add_element(r);
            }
            let mut root = acc.finalize();
            let build = start.elapsed();
            let mut final_records = initial.clone();
            let mut update = std::time::Duration::ZERO;
            let mut finalize = std::time::Duration::ZERO;
            for offset in (0..PAIRS).step_by(batch) {
                let mut remove = Vec::with_capacity(batch);
                let mut add = Vec::with_capacity(batch);
                for j in offset..(offset + batch).min(PAIRS) {
                    let pos = (7919 * j) % n;
                    remove.push(initial[pos]);
                    let new = records[n + j];
                    add.push(new);
                    final_records[pos] = new;
                }
                remove.sort_unstable();
                add.sort_unstable();
                let start = Instant::now();
                for r in remove {
                    acc.remove_element(r);
                }
                for r in add {
                    acc.add_element(r);
                }
                update += start.elapsed();
                let start = Instant::now();
                root = acc.finalize();
                finalize += start.elapsed();
            }
            let mut independent_rebuild = MuHash::new();
            for r in final_records.iter().rev() {
                independent_rebuild.add_element(r);
            }
            assert_eq!(root, independent_rebuild.finalize());
            if n == 10_000 {
                assert_eq!(root.to_string(), R10K);
            } else if n == 200_000 {
                assert_eq!(root.to_string(), R200K);
            }
            println!(
                "RQ01_MUHASH n={n} batch={batch} rep={rep} build_ms={:.3} update_ms={:.3} finalize_ms={:.3} root={root} PASS",
                build.as_secs_f64() * 1000.0,
                update.as_secs_f64() * 1000.0,
                finalize.as_secs_f64() * 1000.0
            );
        }
    }
}
