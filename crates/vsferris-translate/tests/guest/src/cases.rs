use std::collections::{BTreeMap, HashMap};
use std::hint::black_box;

pub const CASES: &[fn(i64) -> i64] = &[
    integers_32,
    integers_64,
    floats,
    conversions,
    collections,
    dynamic_dispatch,
    branching,
    recursion,
    memory_growth,
    wide_arithmetic,
];

pub fn run(case: i32, seed: i64) -> i64 {
    CASES[case as usize](black_box(seed))
}

fn mix(hash: i64, value: i64) -> i64 {
    hash.wrapping_mul(1_099_511_628_211) ^ value
}

fn integers_32(seed: i64) -> i64 {
    let a = seed as i32;
    let b = (seed >> 17) as i32 | 1;
    let (ua, ub) = (a as u32, b as u32);
    [
        a.wrapping_add(b) as i64,
        a.wrapping_sub(b) as i64,
        a.wrapping_mul(b) as i64,
        a.wrapping_div(b) as i64,
        a.wrapping_rem(b) as i64,
        (ua / ub) as i64,
        (ua % ub) as i64,
        a.wrapping_shl(ub) as i64,
        a.wrapping_shr(ub) as i64,
        ua.wrapping_shr(ub) as i64,
        a.rotate_left(ub) as i64,
        a.rotate_right(ub) as i64,
        a.leading_zeros() as i64,
        a.trailing_zeros() as i64,
        a.count_ones() as i64,
        (a < b) as i64,
        (ua < ub) as i64,
        (a as i8) as i64,
        (a as i16) as i64,
        i64::from(ua),
    ]
    .into_iter()
    .fold(0, mix)
}

fn integers_64(seed: i64) -> i64 {
    let a = seed;
    let b = seed.rotate_left(23) | 1;
    let (ua, ub) = (a as u64, b as u64);
    [
        a.wrapping_add(b),
        a.wrapping_sub(b),
        a.wrapping_mul(b),
        a.wrapping_div(b),
        a.wrapping_rem(b),
        (ua / ub) as i64,
        (ua % ub) as i64,
        a.wrapping_shl(b as u32),
        a.wrapping_shr(b as u32),
        ua.wrapping_shr(b as u32) as i64,
        a.rotate_left(b as u32),
        a.rotate_right(b as u32),
        a.leading_zeros() as i64,
        a.trailing_zeros() as i64,
        a.count_ones() as i64,
        (a > b) as i64,
        (ua >= ub) as i64,
    ]
    .into_iter()
    .fold(0, mix)
}

fn floats(seed: i64) -> i64 {
    let a = (seed % 100_000) as f32 / 7.0;
    let b = ((seed >> 9) % 1000) as f32 / 3.0 + 0.5;
    let c = f64::from(a) * 1.000_000_1;
    let d = f64::from(b);
    let singles = [
        a + b,
        a - b,
        a * b,
        a / b,
        a.abs().sqrt(),
        a.floor(),
        a.ceil(),
        a.trunc(),
        a.round_ties_even(),
        a.min(b),
        a.max(b),
        a.copysign(-b),
        -a,
    ];
    let doubles = [
        c + d,
        c * d,
        c / d,
        c.abs().sqrt(),
        c.floor(),
        c.round_ties_even(),
        c.min(d),
        c.max(d),
        c.copysign(-d),
    ];
    let hash = singles
        .iter()
        .fold(0, |hash, v| mix(hash, i64::from(v.to_bits())));
    doubles
        .iter()
        .fold(hash, |hash, v| mix(hash, v.to_bits() as i64))
}

fn conversions(seed: i64) -> i64 {
    let wild = [
        seed as f64,
        seed as f64 * 1e12,
        -(seed as f64),
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
    ];
    let mut hash = 0;
    for value in black_box(wild) {
        hash = mix(hash, value as i32 as i64);
        hash = mix(hash, value as u32 as i64);
        hash = mix(hash, value as i64);
        hash = mix(hash, value as u64 as i64);
        hash = mix(hash, i64::from((value as f32) as i32));
    }
    hash = mix(hash, i64::from((seed as f32).to_bits()));
    hash = mix(hash, i64::from((seed as u64 as f32).to_bits()));
    mix(hash, (seed as u64 as f64).to_bits() as i64)
}

fn collections(seed: i64) -> i64 {
    let count = seed.unsigned_abs() % 500 + 1;
    let mut hashed = HashMap::new();
    let mut ordered = BTreeMap::new();
    for i in 0..count {
        let key = format!("orc-{}", i.wrapping_mul(seed as u64) % 977);
        *hashed.entry(key.clone()).or_insert(0u64) += i;
        ordered.insert(key, i);
    }
    let mut entries: Vec<_> = hashed.iter().collect();
    entries.sort_unstable();
    let text = format!("{entries:?}|{ordered:?}|{:.3}", count as f64 / 7.0);
    text.bytes().fold(0, |hash, byte| mix(hash, byte.into()))
}

trait Creature {
    fn threat(&self, distance: i64) -> i64;
}

struct Orc(i64);
struct Troll(i64);

impl Creature for Orc {
    fn threat(&self, distance: i64) -> i64 {
        self.0.wrapping_mul(3).wrapping_sub(distance)
    }
}

impl Creature for Troll {
    fn threat(&self, distance: i64) -> i64 {
        self.0.wrapping_mul(11).wrapping_add(distance)
    }
}

fn dynamic_dispatch(seed: i64) -> i64 {
    let creatures: Vec<Box<dyn Creature>> = (0..40)
        .map(|i| {
            if (seed >> (i % 60)) & 1 == 0 {
                Box::new(Orc(i)) as Box<dyn Creature>
            } else {
                Box::new(Troll(i))
            }
        })
        .collect();
    let operations: [fn(i64, i64) -> i64; 3] = [i64::wrapping_add, i64::wrapping_mul, mix];
    creatures.iter().enumerate().fold(seed, |total, (i, c)| {
        black_box(operations)[i % 3](total, c.threat(i as i64))
    })
}

fn branching(seed: i64) -> i64 {
    let mut state = seed;
    let mut total = 0i64;
    'outer: for i in 0..2000 {
        let step = match state.rem_euclid(9) {
            0 => 3,
            1 => state >> 3,
            2 => {
                total += 1;
                continue;
            }
            3 => -7,
            4 => i * i,
            5 if i > 1500 => break 'outer,
            5 => 11,
            6 => state ^ i,
            7 => 1,
            _ => 1234,
        };
        for _ in 0..(step & 3) {
            total = total.wrapping_add(step);
        }
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(step);
    }
    mix(state, total)
}

fn ackermann(m: u64, n: u64) -> u64 {
    match (m, n) {
        (0, n) => n + 1,
        (m, 0) => ackermann(black_box(m - 1), 1),
        (m, n) => ackermann(m - 1, ackermann(m, black_box(n - 1))),
    }
}

fn recursion(seed: i64) -> i64 {
    ackermann(2, seed.unsigned_abs() % 50) as i64
}

fn memory_growth(seed: i64) -> i64 {
    let mut chunks = Vec::new();
    for i in 0..64u64 {
        chunks.push(vec![(seed as u64).wrapping_add(i); 8192]);
    }
    let mut bytes = vec![7u8; 300_000];
    bytes.copy_within(100..200_000, 50);
    bytes[1000..2000].fill(seed as u8);
    let hash = chunks
        .iter()
        .fold(0, |hash, chunk| mix(hash, chunk[chunk.len() / 2] as i64));
    bytes
        .iter()
        .fold(hash, |hash, &byte| mix(hash, byte.into()))
}

fn wide_arithmetic(seed: i64) -> i64 {
    let a = u128::from(seed as u64) * 0x9E37_79B9_7F4A_7C15;
    let b = a.wrapping_mul(a) / (u128::from(seed as u32) + 1);
    let c = (seed as i128) * -12_345_678_901_234_567;
    mix(mix(b as i64, (b >> 64) as i64), (c >> 40) as i64)
}
