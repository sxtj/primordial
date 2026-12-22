//! Where a cell's copy ends up: the arrangement of the bytes it leaves in a partner, whatever route
//! and however many writes it took. The net effect of copying, where [`crate::method`] is its motion.

use crate::machine::{Halt, Machine};
use crate::method::CAP;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Net {
    /// The copy comes out back to front.
    Mirrored,
    /// The copy comes out the same way round.
    Forward,
    /// Anything else (stretched, squeezed, one byte repeated).
    Other,
}

/// Fewer neighbouring pairs than this is no arrangement.
const MIN_PAIRS: usize = 8;

/// The arrangement `cell` makes within [`CAP`] steps or, if that shows none because the budget ran
/// out, within `max_steps`, so that copying slowly is no way out.
pub fn of(m: &dyn Machine, cell: &[u8], max_steps: u32) -> Option<Net> {
    match within(m, cell, CAP.min(max_steps)) {
        (None, true) if max_steps > CAP => within(m, cell, max_steps).0,
        (found, _) => found,
    }
}

/// Run `cell` alone, first, against an empty partner, for at most `cap` steps. Every partner byte
/// written by a copy has a source: the byte of `cell` it came from at the last such write, followed
/// through any copies in between. From each written byte to the next one along, compare the change in
/// source with the change in place: the commonest of the three decides (a tie goes to the first in
/// [`Net`]). Writes by either pointer count: next to an empty partner the other pointer has nothing to
/// run but this cell's code, and counting only the cell's own let a program label itself by scribbles
/// that the real copy then covers. Also returns whether the budget ran out.
pub fn within(m: &dyn Machine, cell: &[u8], cap: u32) -> (Option<Net>, bool) {
    let half = cell.len();
    let mut tape = cell.to_vec();
    tape.resize(2 * half, 0);
    let mut trace = Vec::new();
    let cut = m.run(&mut tape, cap, Some(&mut trace)).halt == Halt::Budget;
    let mut origin: Vec<usize> = (0..2 * half).collect();
    let mut source = vec![None; half];
    for (from, to) in trace.iter().filter_map(|s| s.copy).map(|(from, to)| (from as usize, to as usize)) {
        origin[to] = origin[from];
        if to >= half {
            source[to - half] = Some(origin[to]).filter(|&o| o < half); // the partner's own blanks are no copy
        }
    }
    (arranged(&source), cut)
}

fn arranged(source: &[Option<usize>]) -> Option<Net> {
    let written: Vec<(i32, i32)> = source.iter().enumerate().filter_map(|(to, s)| s.map(|from| (from as i32, to as i32))).collect();
    let mut count = [0usize; 3];
    for w in written.windows(2) {
        let (from, to) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        count[if from == -to { 0 } else if from == to { 1 } else { 2 }] += 1;
    }
    if count.iter().sum::<usize>() < MIN_PAIRS {
        return None;
    }
    let top = *count.iter().max().unwrap();
    count.iter().position(|&c| c == top).map(|i| [Net::Mirrored, Net::Forward, Net::Other][i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{classes, same_program};
    use crate::machine::{MachineCfg, Schedule, bff, build};
    use crate::method;

    /// `0` is a zero byte, `8` the byte 8 (data, used as a counter).
    fn cell(code: &str) -> Vec<u8> {
        format!("{code:64}").bytes().map(|b| if b == b'0' { 0 } else if b == b'8' { 8 } else { b }).collect()
    }

    /// `code`'s arrangement, and whether it copies its program into an empty partner and keeps its own.
    fn run(code: &str) -> (Option<Net>, bool) {
        let MachineCfg::Head(mut h) = bff();
        h.schedule = Schedule::Concurrent;
        let m = build(&MachineCfg::Head(h)).unwrap();
        let cell = cell(code);
        let mut tape = [&cell[..], &[0; 64]].concat();
        m.run(&mut tape, 1 << 13, None);
        let class = classes(&*m);
        (of(&*m, &cell, 1 << 13), tape.chunks(64).all(|half| same_program(&class, half, &cell)))
    }

    /// The common copy loop and every disguise that leaves the copy arranged as before.
    #[test]
    fn disguises_keep_the_arrangement() {
        for code in [
            "[{.>]                 >     -     - >                     ]>.{[",
            "[{.>]   ,<> , >       >     -     - >     }               ]>.{[", // junk outside the loop
            "[{<>.}{>]             >     -     - >                  ]>{}.><{[", // junk inside it
            "[  {    .  >   ]      >     -     - >          ]   >  .    {   [", // respaced
            "[>{.]                 >     -     - >                     ].{>[", // loop body reordered
            "[{.>{.>{.>]           >     -     - >               ]>.{>.{>.{[", // unrolled
            "[<,}]                 >     -     - >                     ]},<[", // heads swapped
            "  [{..>]                >     -     - >                ]>..{[   ", // every byte written twice
            "  [.{.>]                >     -     - >                ]>.{.[   ", // and once more, in the last place
            "[{{.>>]                >     -     - >                 ]>>.{{[", // every other byte only
        ] {
            assert_eq!(run(code).0, Some(Net::Mirrored), "{code}");
        }
        let slow = format!("[{{.>{}]", "<>".repeat(24)); // no method within the cap: see `method`
        assert_eq!(run(&slow).0, Some(Net::Mirrored));
        let slower = format!("{}[{{.>{}]", " ".repeat(4), "<>".repeat(27));
        assert_eq!(run(&slower).0, Some(Net::Mirrored));
    }

    /// Hand-made forward copiers. `[}}}}}}}}-]` walks the write head 64 bytes on, counted down by the byte 8.
    #[test]
    fn copying_forwards_is_another_arrangement() {
        for code in [
            "[}>]<[<]>[.>}]..................................................",
            "8[}}}}}}}}-]++++++++[.>}].<]                                   0",
            "8[}}}}}}}}-]++++++++[.>}].<]        0000000000000000000000000000",
            "8[}}}}}}}}-]++++++++[..>}]..<]      0000000000000000000000000000", // every byte written twice
            "0>}}[>}}]}.<{[.<{].>]                                          0", // from the end to the start
        ] {
            assert_eq!(run(code), (Some(Net::Forward), true), "{code}");
        }
        for code in ["", "[}>]", "[.>]"] {
            assert_ne!(run(code).0, Some(Net::Forward), "{code}");
        }
        assert_eq!((run("").0, run("[}>]").0), (None, None)); // no copies, no arrangement
    }

    /// Found by mutating run 1's winner: the partner's pointer makes the (mirrored) copy, while the cell's own
    /// makes none, or first scribbles something that looks forward.
    #[test]
    fn copies_made_by_the_partners_pointer_count() {
        for code in ["   >  - [[{>0         ]     ,      ,     ]         ]>.{[[  -    ", "      - [[{[>]         ]     ,  <   ,     ]         ]>.{[[  -   "] {
            assert_eq!(run(code), (Some(Net::Mirrored), true), "{code}");
        }
    }

    /// Known hole, kept as it is (RESEARCH.md, experiment 12): a program that copies only next to a live partner
    /// shows nothing here. This one waits for a non-zero byte where the partner starts.
    #[test]
    fn known_hole() {
        let MachineCfg::Head(mut h) = bff();
        h.schedule = Schedule::Concurrent;
        let m = build(&MachineCfg::Head(h)).unwrap();
        let shy = cell("<[>[{.>]]                                                       ");
        assert_eq!(of(&*m, &shy, 1 << 13), None);
        assert_eq!(method::of(&*m, &shy), None);
        let mut tape = [&shy[..], &[b' '; 64]].concat();
        let e = m.run(&mut tape, 1 << 13, None);
        assert!(e.copies[0][1] >= 64);
    }
}
