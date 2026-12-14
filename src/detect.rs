//! Replication detector. It works on bytes alone, so it applies to any instruction set: during a
//! collision, did one cell's code turn up in its partner, and did the source keep it?
//!
//! A cell's code is its set of informative K-byte windows: windows with at least 3 instruction
//! bytes of at least 2 kinds. Zeros, data and runs like `[[[[[[` never count, which is what fooled
//! high-order entropy during zero-poisoning. Windows match anywhere in the target and in either
//! direction, so shifted and reversed copies count.

use crate::machine::Machine;

pub const K: usize = 6;
/// A source needs this many informative windows to count as carrying code.
const MIN_WINDOWS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Flow {
    #[default]
    None = 0,
    /// Most of the source's code is newly in the target and the source lost it: matter moved.
    Transfer = 1,
    /// Most of the source's code is newly in the target and the source kept it: a copy.
    Copy = 2,
}

/// Reusable buffers, one per worker.
#[derive(Default)]
pub struct Scratch {
    code: [Vec<(u64, u64)>; 2],
    win: [Vec<u64>; 4],
}

fn pack<'a>(w: impl Iterator<Item = &'a u8>) -> u64 {
    w.fold(0, |h, &b| h << 8 | b as u64)
}

/// Instruction class of every byte value (0 = data), looked up once instead of per byte.
pub fn classes(m: &dyn Machine) -> [u8; 256] {
    std::array::from_fn(|b| m.class(b as u8))
}

/// Informative windows of `cell` as (forward, reversed) packed keys.
fn code(class: &[u8; 256], cell: &[u8], out: &mut Vec<(u64, u64)>) {
    out.clear();
    let k = K.min(cell.len());
    // quick reject (the common case in a pre-life soup): no window holds 3 instruction bytes
    let op = |i: usize| (class[cell[i] as usize] != 0) as usize;
    let (mut run, mut best) = (0, 0);
    for i in 0..cell.len() {
        run = run + op(i) - if i >= k { op(i - k) } else { 0 };
        best = best.max(run);
    }
    if best < 3 {
        return;
    }
    for w in cell.windows(k) {
        let mut ops = w.iter().map(|&b| class[b as usize]).filter(|&c| c != 0);
        let first = ops.next();
        let (n, mixed) = ops.fold((1, false), |(n, mixed), c| (n + 1, mixed || Some(c) != first));
        if first.is_some() && n >= 3 && mixed {
            out.push((pack(w.iter()), pack(w.iter().rev())));
        }
    }
}

/// A cell's code as a sorted set of orientation-free window keys: two cells that share most keys
/// carry the same code, even shifted or reversed (used to group genotypes into species).
pub fn signature(class: &[u8; 256], cell: &[u8]) -> Vec<u64> {
    let mut c = Vec::new();
    code(class, cell, &mut c);
    let mut s: Vec<u64> = c.into_iter().map(|(f, r)| f.min(r)).collect();
    s.sort_unstable();
    s.dedup();
    s
}

/// Do two cells hold the same program: the same instruction sequence once data is removed,
/// forwards or reversed? Shifted, respaced and mirrored copies of a program count as the same.
pub fn same_program(class: &[u8; 256], a: &[u8], b: &[u8]) -> bool {
    let op = |x: &&u8| class[**x as usize] != 0;
    a.iter().filter(op).eq(b.iter().filter(op)) || a.iter().filter(op).eq(b.iter().rev().filter(op))
}

fn windows(cell: &[u8], out: &mut Vec<u64>) {
    out.clear();
    out.extend(cell.windows(K.min(cell.len())).map(|w| pack(w.iter())));
    out.sort_unstable();
}

fn flow(code: &[(u64, u64)], dst0: &[u64], dst1: &[u64], src1: &[u64]) -> Flow {
    if code.len() < MIN_WINDOWS {
        return Flow::None;
    }
    let has = |set: &[u64], x: u64| set.binary_search(&x).is_ok();
    let new = |x: u64| has(dst1, x) && !has(dst0, x);
    let gained = code.iter().filter(|&&(f, r)| new(f) || new(r)).count();
    if gained * 2 < code.len() {
        return Flow::None;
    }
    let kept = code.iter().filter(|&&(f, r)| has(src1, f) || has(src1, r)).count();
    if kept * 2 >= code.len() { Flow::Copy } else { Flow::Transfer }
}

/// Flows `[into a, into b]` for a collision of cells `a0`, `b0` that became `a1`, `b1`.
pub fn flows(class: &[u8; 256], a0: &[u8], b0: &[u8], a1: &[u8], b1: &[u8], s: &mut Scratch) -> [Flow; 2] {
    // a side that did not change cannot have received anything
    let recv = [a0 != a1, b0 != b1];
    if !recv[0] && !recv[1] {
        return [Flow::None; 2];
    }
    code(class, b0, &mut s.code[0]); // could flow into a
    code(class, a0, &mut s.code[1]); // could flow into b
    let live = |i: usize| recv[i] && s.code[i].len() >= MIN_WINDOWS;
    if !live(0) && !live(1) {
        return [Flow::None; 2];
    }
    for (cell, w) in [a0, b0, a1, b1].into_iter().zip(&mut s.win) {
        windows(cell, w);
    }
    let [wa0, wb0, wa1, wb1] = &s.win;
    [
        if live(0) { flow(&s.code[0], wa0, wa1, wb1) } else { Flow::None },
        if live(1) { flow(&s.code[1], wb0, wb1, wa1) } else { Flow::None },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::{bff, build};

    fn palindrome() -> Vec<u8> {
        let mut p = b"[[{.>]-]".to_vec();
        p.resize(56, b' ');
        p.extend_from_slice(b"]-]>.{[[");
        p
    }

    fn check(a0: &[u8], b0: &[u8], a1: &[u8], b1: &[u8]) -> [Flow; 2] {
        flows(&classes(&*build(&bff()).unwrap()), a0, b0, a1, b1, &mut Scratch::default())
    }

    #[test]
    fn replicator_copy_is_detected() {
        let m = build(&bff()).unwrap();
        let a0 = palindrome();
        let mut tape = [a0.clone(), vec![b'x'; 56]].concat();
        m.run(&mut tape, 1 << 13, None);
        let (a1, b1) = tape.split_at(56);
        assert_eq!(check(&a0, &[b'x'; 56], a1, b1), [Flow::None, Flow::Copy]);
    }

    #[test]
    fn same_program_ignores_shift_spacing_and_mirroring() {
        let class = classes(&*build(&bff()).unwrap());
        let a = b"  [{.>]   ]>.{[ ";
        assert!(same_program(&class, a, b"[{.>]  ]>.{[    "));
        assert!(same_program(&class, a, b" [{.>]]>.{[     "));
        assert!(same_program(&class, a, &a.iter().rev().copied().collect::<Vec<_>>()));
        assert!(!same_program(&class, a, b"  [{.>]   ]>.{[["));
    }

    #[test]
    fn moved_code_is_a_transfer() {
        let code = palindrome();
        let data = vec![b'x'; 56];
        assert_eq!(check(&code, &data, &data, &code), [Flow::None, Flow::Transfer]);
    }

    #[test]
    fn shifted_reversed_copy_counts_and_trivia_does_not() {
        let a0: Vec<u8> = b"..[<,}]>{-+.]..xxxxxxxxxxxxxxxxx".to_vec();
        let mut b1 = vec![b'x'; 32];
        let rev: Vec<u8> = a0[..15].iter().rev().copied().collect();
        b1[9..24].copy_from_slice(&rev);
        assert_eq!(check(&a0, &[b'x'; 32], &a0, &b1)[1], Flow::Copy);
        // zeros, a single repeated instruction, or unchanged cells carry no code
        assert_eq!(check(&[0; 32], &[b'x'; 32], &[0; 32], &[0; 32]), [Flow::None; 2]);
        assert_eq!(check(&[b'['; 32], &[b'x'; 32], &[b'['; 32], &[b'['; 32]), [Flow::None; 2]);
        assert_eq!(check(&a0, &a0, &a0, &a0), [Flow::None; 2]);
    }
}
