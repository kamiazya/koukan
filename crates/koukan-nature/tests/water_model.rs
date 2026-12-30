//! The step of the water against its model in `formal/`: the same heights for small pools, and the energy that the model
//! proves no step can increase, for pools in which every cell damps differently.
#![cfg(feature = "water")]

use koukan_nature::water::grid::elias_step;
use koukan_util::rng::Rng;

/// The numbers of a line, written as `3` or `-3/4`. All of them have at most 24 binary digits.
fn numbers(line: &str) -> Vec<f32> {
    line.split(' ')
        .skip(1)
        .map(|x| {
            let (over, under) = x.split_once('/').unwrap_or((x, "1"));
            over.parse::<f32>().unwrap() / under.parse::<f32>().unwrap()
        })
        .collect()
}

/// `water-model.txt` has pools of 7 cells a side: what is kept, the heights now and before, and those after each step.
#[test]
fn the_steps_of_the_model_hold() {
    let text = include_str!("water-model.txt");
    let (mut keep, mut now, mut before, mut steps) = (Vec::new(), Vec::new(), Vec::new(), 0);
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let values = numbers(line);
        assert_eq!(values.len(), 49);
        match line.split(' ').next().unwrap() {
            "keep" => keep = values,
            "now" => now = values,
            "before" => before = values,
            "after" => {
                elias_step(7, &now, &mut before, &keep);
                std::mem::swap(&mut now, &mut before);
                assert_eq!(now, values, "step {steps}");
                steps += 1;
            }
            name => panic!("{name}"),
        }
    }
    assert_eq!(steps, 16);
}

/// `energy` in `formal/KoukanFormal/Water.lean`, for a height and the one before it.
fn energy(n: usize, keep: &[f32], now: &[f32], before: &[f32]) -> f64 {
    let at = |field: &[f32], k: usize| f64::from(field[k]);
    let wet = (0..n * n).filter(|&k| keep[k] > 0.0);
    wet.map(|k| {
        let around = at(before, k - 1) + at(before, k + 1) + at(before, k - n) + at(before, k + n);
        f64::midpoint(1.0 / at(keep, k), 1.0) * (at(now, k).powi(2) + at(before, k).powi(2)) - at(now, k) * around / 2.0
    })
    .sum()
}

/// Every step takes from the energy what `energy_step` says, and no height is above the bound of `bounded`, for 300 pools of
/// 12 cells a side with leaves, walls and other factors anywhere. The proofs are about exact numbers; here the rounding of
/// `f32` adds up.
#[test]
fn no_step_adds_energy() {
    const N: usize = 12;
    const MOST: f32 = 0.97;
    let mut rng = Rng::new(7);
    let (mut off, mut highest) = (0.0f64, 0.0f64);
    for _ in 0..300 {
        let inner = |k: usize| (1..N - 1).contains(&(k % N)) && (1..N - 1).contains(&(k / N));
        let some = rng.next_f32();
        let keep: Vec<f32> = (0..N * N)
            .map(|k| match (inner(k), rng.index(4)) {
                (false, _) | (_, 0) => 0.0,
                (_, 1) => MOST * 0.6,
                (_, 2) => MOST * (1.0 - some * rng.next_f32()),
                _ => MOST,
            })
            .collect();
        let mut water = || -> Vec<f32> { keep.iter().map(|&k| if k > 0.0 { rng.signed() } else { 0.0 }).collect() };
        let (mut now, mut before) = (water(), water());
        let first = energy(N, &keep, &now, &before);
        let most = f64::from(*keep.iter().max_by(|a, b| a.total_cmp(b)).unwrap());
        let mut has = first;
        for _ in 0..300 {
            let old = before.clone();
            elias_step(N, &now, &mut before, &keep);
            std::mem::swap(&mut now, &mut before);
            let taken: f64 = (0..N * N)
                .filter(|&k| keep[k] > 0.0)
                .map(|k| (1.0 / f64::from(keep[k]) - 1.0) / 2.0 * (f64::from(now[k]) - f64::from(old[k])).powi(2))
                .sum();
            let left = energy(N, &keep, &now, &before);
            off = off.max((left + taken - has).abs() / has);
            has = left;
            let height = now.iter().fold(0.0f64, |h, &x| h.max(f64::from(x).abs()));
            highest = highest.max(height / (2.0 * first / (1.0 - most)).sqrt());
        }
    }
    println!("a step is off by {off:e} of the energy at most, and heights reach {highest} of the bound");
    assert!(off < 3e-7, "a step is off by {off:e} of the energy");
    assert!(highest <= 1.0, "a height is {highest} times the bound");
}
