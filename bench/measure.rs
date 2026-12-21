// Shared driver for both compilers. Time diff, allocation and drop only.
use std::hint::black_box;
use std::time::Instant;

fn measure(case: &str, old: &[u32], new: &[u32]) {
    let patch = diff::diff(old, new);
    assert_eq!(patch.len(), new.len());
    let mut writes = 0;
    for (i, op) in patch.iter().enumerate() {
        let value = new[i];
        if old.get(i) == Some(&value) {
            assert_eq!(*op, None);
        } else {
            assert_eq!(*op, Some(value));
            writes += 1;
        }
    }
    let rounds = 1000000 / old.len();
    for _ in 0..5 {
        let start = Instant::now();
        for _ in 0..rounds {
            black_box(diff::diff(black_box(old), black_box(new)));
        }
        let ns = start.elapsed().as_nanos() / rounds as u128;
        println!(
            "{},{},{},{},{}",
            old.len(),
            case,
            writes,
            patch.capacity() * std::mem::size_of::<Option<u32>>(),
            ns
        );
    }
}

fn main() {
    for n in [1000u32, 10000, 100000] {
        let old: Vec<u32> = (0..n).collect();
        let mut new = old.clone();
        new[old.len() / 2] = n;
        measure("replace", &old, &new);
        new = old.clone();
        new.insert(old.len() / 2, n);
        measure("insert", &old, &new);
        new = old.clone();
        new.remove(old.len() / 2);
        measure("remove", &old, &new);
        new = old.clone();
        new.reverse();
        measure("reverse", &old, &new);
    }
}
