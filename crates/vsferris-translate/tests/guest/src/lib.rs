pub mod cases;

#[unsafe(no_mangle)]
pub extern "C" fn run(case: i32, seed: i64) -> i64 {
    cases::run(case, seed)
}
