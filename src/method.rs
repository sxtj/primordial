//! How a cell copies, measured by running it and never read from its code. Programs that look
//! different but move their heads the same way share a method.

use crate::machine::Machine;
use std::cmp::Reverse;

/// (step of the head it reads from, step of the head it writes to) between one copied byte and the next.
pub type Method = (i16, i16);

/// Budget of the measuring run. Like any budget it covers both pointers of the concurrent schedule.
pub const CAP: u32 = 1500;
/// Fewer recorded steps than this is no method.
const MIN_STEPS: usize = 32;

/// The method of `cell`: see [`within`], at the fixed [`CAP`] that the disease law uses.
pub fn of(m: &dyn Machine, cell: &[u8]) -> Option<Method> {
    within(m, cell, CAP)
}

/// Run `cell` alone, first, against an empty partner, for at most `cap` steps. Of the bytes its own
/// pointer copied into the partner, take each one and the next, and how far the two heads moved in
/// between, the short way round the tape (a tie, half the tape, counts as forwards). The commonest
/// such step is the method; a tie goes to the smallest pair.
pub fn within(m: &dyn Machine, cell: &[u8], cap: u32) -> Option<Method> {
    let (half, n) = (cell.len(), 2 * cell.len() as i32);
    let mut tape = cell.to_vec();
    tape.resize(2 * half, 0);
    let mut trace = Vec::new();
    m.run(&mut tape, cap, Some(&mut trace));
    let writes: Vec<(u16, u16)> =
        trace.iter().filter(|s| s.thread == 0).filter_map(|s| s.copy).filter(|&(_, to)| to as usize >= half).collect();
    let step = |a: u16, b: u16| {
        let d = (b as i32 - a as i32).rem_euclid(n);
        (if d > n / 2 { d - n } else { d }) as i16
    };
    let mut steps: Vec<Method> = writes.windows(2).map(|w| (step(w[0].0, w[1].0), step(w[0].1, w[1].1))).collect();
    if steps.len() < MIN_STEPS {
        return None;
    }
    steps.sort_unstable();
    steps.chunk_by(|a, b| a == b).max_by_key(|r| (r.len(), Reverse(r[0]))).map(|r| r[0])
}

/// `+1/-1`: reads forwards, writes backwards.
pub fn show(m: Method) -> String {
    format!("{:+}/{:+}", m.0, m.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{classes, same_program};
    use crate::machine::{MachineCfg, Schedule, bff, build};

    /// `code`'s method, and whether it copies its program into an empty partner and keeps its own.
    fn run(schedule: Schedule, code: &str) -> (Option<Method>, bool) {
        let MachineCfg::Head(mut h) = bff();
        h.schedule = schedule;
        let m = build(&MachineCfg::Head(h)).unwrap();
        let cell = format!("{code:64}").into_bytes();
        let mut tape = [&cell[..], &[0; 64]].concat();
        m.run(&mut tape, 1 << 13, None);
        let class = classes(&*m);
        (of(&*m, &cell), tape.chunks(64).all(|half| same_program(&class, half, &cell)))
    }

    /// The common copy loop, dressed up in every way that does not change how it copies.
    #[test]
    fn disguises_keep_the_method() {
        for code in [
            "[{.>]                 >     -     - >                     ]>.{[",
            "[{.>]   ,<> , >       >     -     - >     }               ]>.{[", // junk outside the loop
            "[{<>.}{>]             >     -     - >                  ]>{}.><{[", // junk inside it
            "[  {    .  >   ]      >     -     - >          ]   >  .    {   [", // respaced
            "[>{.]                 >     -     - >                     ].{>[", // loop body reordered
            "[{.>{.>{.>]           >     -     - >               ]>.{>.{>.{[", // unrolled
            "[<,}]                 >     -     - >                     ]},<[", // heads swapped: `,` reads where `.` writes
        ] {
            let (method, _) = run(Schedule::Concurrent, code);
            assert_eq!(method, Some((1, -1)), "{code}");
        }
    }

    /// It finds the end of its own cell with both heads, walks one back to the start, and copies forwards.
    const FORWARDS: &str = "[}>]<[<]>[.>}]..................................................";

    #[test]
    fn another_way_to_copy_is_another_method() {
        assert_eq!(run(Schedule::Concurrent, FORWARDS), (Some((1, 1)), true));
        assert_eq!(run(Schedule::Sequential, FORWARDS), (Some((1, 1)), true));
        assert_eq!(run(Schedule::Concurrent, "[{.>]").0, Some((1, -1)));
        assert_eq!(run(Schedule::Concurrent, "").0, None);
        assert_eq!(run(Schedule::Concurrent, "[}>]").0, None); // walks, never copies
    }

    /// Known escapes, kept as they are (RESEARCH.md, experiment 11): writing every byte twice, or copying
    /// too slowly for the cap, changes the measured method but not the way of copying.
    #[test]
    fn known_loopholes() {
        for code in ["  [{..>]                >     -     - >                ]>..{[   ", "  [.{.>]                >     -     - >                ]>.{.[   "] {
            let (method, copies) = run(Schedule::Concurrent, code);
            assert!(copies && method.is_some_and(|m| m != (1, -1)), "{code} {method:?}");
        }
        let slow = format!("[{{.>{}]", "<>".repeat(24));
        assert_eq!(run(Schedule::Concurrent, &slow).0, None);
        assert_eq!(within(&*build(&bff()).unwrap(), format!("{slow:64}").as_bytes(), 1 << 13), Some((1, -1)));
    }
}
