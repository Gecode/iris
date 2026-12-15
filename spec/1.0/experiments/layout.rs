// rustc -O -C target-cpu=native layout.rs && ./layout
use std::{hint::black_box, time::Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
struct Step {
    machine: i64,
    duration: i64,
}

fn step(i: usize) -> Step {
    let machine = (i as i64 * 13 + (i >> 5) as i64) & 31;
    let duration = (i as u32).wrapping_mul(2654435761) >> 25;
    Step {
        machine,
        duration: duration as i64,
    }
}

fn measure<T>(times: &mut Vec<f64>, n: usize, mut run: impl FnMut() -> T) {
    // At least 4M steps per sample, also for the smaller data set.
    let passes = 4194304 / n;
    let start = Instant::now();
    for _ in 0..passes {
        black_box(run());
    }
    times.push(start.elapsed().as_secs_f64() * 1e9 / (passes * n) as f64);
}

fn main() {
    for n in [131072, 4194304] {
        let mut rows = Vec::with_capacity(n);
        let mut machines = Vec::with_capacity(n);
        let mut durations = Vec::with_capacity(n);
        let mut times: [Vec<f64>; 6] = Default::default();
        for round in 0..=16 {
            // Complete both builds before reads. Swap which layout goes first.
            for op in [0, 1, 2, 3, 4, 5] {
                let k = op ^ (round % 2);
                let samples = &mut times[k];
                match k {
                    0 => measure(samples, n, || {
                        rows.clear();
                        for i in 0..black_box(n) {
                            rows.push(step(i));
                        }
                        black_box(rows.as_slice());
                    }),
                    1 => measure(samples, n, || {
                        machines.clear();
                        durations.clear();
                        for i in 0..black_box(n) {
                            let s = step(i);
                            machines.push(s.machine);
                            durations.push(s.duration);
                        }
                        black_box((machines.as_slice(), durations.as_slice()));
                    }),
                    2 => measure(samples, n, || {
                        black_box(rows.as_slice())
                            .iter()
                            .map(|s| s.machine * s.duration)
                            .sum::<i64>()
                    }),
                    3 => measure(samples, n, || {
                        black_box(machines.as_slice())
                            .iter()
                            .zip(black_box(durations.as_slice()))
                            .map(|(m, d)| m * d)
                            .sum::<i64>()
                    }),
                    4 => measure(samples, n, || {
                        black_box(rows.as_slice())
                            .iter()
                            .map(|s| s.duration)
                            .sum::<i64>()
                    }),
                    5 => measure(samples, n, || {
                        black_box(durations.as_slice()).iter().sum::<i64>()
                    }),
                    _ => unreachable!(),
                }
            }
            if round == 0 {
                for sample in &mut times {
                    sample.clear();
                }
                assert_eq!((rows.len(), machines.len(), durations.len()), (n, n, n));
                for (i, s) in rows.iter().enumerate() {
                    assert_eq!(
                        *s,
                        Step {
                            machine: machines[i],
                            duration: durations[i]
                        }
                    );
                }
            }
        }
        println!("{n} steps, ns/step, median [middle 50%]");
        for (name, s) in [
            "build rows",
            "build cols",
            "both rows",
            "both cols",
            "one rows",
            "one cols",
        ]
        .iter()
        .zip(&mut times)
        {
            s.sort_by(f64::total_cmp);
            println!(
                "{name:12} {:.3} [{:.3}, {:.3}]",
                (s[7] + s[8]) / 2.,
                (s[3] + s[4]) / 2.,
                (s[11] + s[12]) / 2.
            );
        }
    }
}
