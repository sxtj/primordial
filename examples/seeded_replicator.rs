//! Smallest use of the library: seed a hand-written replicator into a random soup and watch it
//! take over. Run with `cargo run --release --example seeded_replicator` (a few seconds).
use compute::{metrics, Config, Universe};

const LAWS: &str = r#"
seed = 7
mutation_rate = 0.00024

[space]
kind = "well_mixed"

[matter]
cells = 8192
cell_len = 64

[machine]
kind = "head"
ops = { h0_dec = "<", h0_inc = ">", h1_dec = "{", h1_inc = "}", dec = "-", inc = "+", copy_01 = ".", copy_10 = ",", loop_start = "[", loop_end = "]" }

[time]
epochs = 200
max_steps = 8192

# A palindrome: it copies itself backwards into its partner, which reads the same.
[[program]]
code = "[[{.>]-]                                        ]-]>.{[["
count = 16
"#;

fn main() -> Result<(), String> {
    let mut u = Universe::new(Config::parse(LAWS)?)?;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("epoch | self-copies | live cells (running a program) | commonest program");
    while u.epoch() < u.config().time.epochs {
        u.step(threads);
        if u.epoch() % 20 == 0 {
            let s = metrics::measure(&u);
            // The ops above are ASCII, so printing op bytes as-is (and data as spaces) shows the code.
            let code: String = u.cell(s.top_cell).iter()
                .map(|&b| if b"<>{}-+.,[]".contains(&b) { b as char } else { ' ' })
                .collect();
            println!("{:5} | {:11} | {:5} of {} | {code}", s.epoch, s.self_copies, s.live, u.cells());
        }
    }
    Ok(())
}
