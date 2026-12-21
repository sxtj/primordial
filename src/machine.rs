//! Instruction-set laws: what a byte does when it is executed.
//!
//! A [`Machine`] runs a reaction tape in place. Every byte is both instruction and data and
//! the code can write anywhere on the tape, so self-modification is the default, not a feature.
//! New architectures (stack machines, SUBLEQ, ...) plug in by implementing [`Machine`] and adding
//! a [`MachineCfg`] variant.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Why an execution stopped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Halt {
    /// The instruction pointer ran off the end of the tape.
    #[default]
    End = 0,
    /// The step/energy budget was spent.
    Budget = 1,
    /// A loop bracket had no partner.
    Unmatched = 2,
    /// A `halt` primitive executed.
    Op = 3,
}

/// Outcome of one execution. Positions are offsets into the reaction tape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exec {
    /// Energy spent (= instructions executed when every cost is 1).
    pub steps: u32,
    /// Energy spent while the instruction pointer was in the first half of the tape: tells whose
    /// code did the work when two cells collide.
    pub first_half: u32,
    /// Copy instructions that wrote a byte: `copies[from][to]` counts writes into half `to` (0 =
    /// first cell, 1 = second) made by cell `from`: under the sequential schedule, by instructions
    /// located in that half; under the concurrent one, by that cell's own pointer, wherever it
    /// runs (after copying itself, a pointer goes on to run the copy it made).
    pub copies: [[u32; 2]; 2],
    pub ip: u16,
    pub h0: u16,
    pub h1: u16,
    pub halt: Halt,
}

/// One executed instruction, as `trace` records it. `ip`, `h0` and `h1` are tape offsets before it ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// Whose pointer ran it: 0 the first cell's, 1 the second's (always 0 in the sequential schedule).
    pub thread: u8,
    pub op: u8,
    pub ip: u16,
    pub h0: u16,
    pub h1: u16,
    /// Set if it was a copy that wrote a byte: (offset read, offset written).
    pub copy: Option<(u16, u16)>,
}

pub trait Machine: Send + Sync {
    /// Execute `tape` in place until it halts or spends `budget`. With `trace`, push every
    /// executed instruction.
    fn run(&self, tape: &mut [u8], budget: u32, trace: Option<&mut Vec<Step>>) -> Exec;
    /// 0 for inert data, otherwise 1 + primitive id (drives rendering colours and metrics).
    fn class(&self, byte: u8) -> u8;
    /// Printable glyph: the primitive's symbol, `0` for the zero byte, space for other data.
    fn glyph(&self, byte: u8) -> char;
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MachineCfg {
    /// Two-head tape machine: the BFF family (Agüera y Arcas et al. 2024) and its relatives.
    Head(HeadCfg),
}

/// Byte values, written either as characters (`"<"`) or as numbers (`[60, 200]`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Symbols {
    Chars(String),
    Bytes(Vec<u8>),
}

impl Symbols {
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        match self {
            Symbols::Bytes(b) => Ok(b.clone()),
            Symbols::Chars(s) => s
                .chars()
                .map(|c| u8::try_from(c as u32).map_err(|_| format!("`{c}` is not one byte; use a byte array")))
                .collect(),
        }
    }
}

/// Encoding and semantics: which byte values trigger which primitive, and what each costs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadCfg {
    /// Primitive name -> byte values that encode it. Unlisted bytes are inert data.
    pub ops: BTreeMap<String, Symbols>,
    /// Primitive name -> energy cost per execution (default 1; `nop` covers data bytes).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cost: BTreeMap<String, u32>,
    /// Where copies may land: `any` byte (BFF), or only onto `zero` bytes, so copying consumes free
    /// substrate and existing structure must be broken down (or decay) before it can be overwritten.
    #[serde(default, skip_serializing_if = "CopyInto::is_any")]
    pub copy_into: CopyInto,
    /// Who executes in a collision: `sequential` (BFF) runs one pointer from the start of the
    /// first cell, so the second cell's code only runs if the first cell's code lets it; with
    /// `concurrent`, each cell runs its own pointer and heads from its own start, one instruction
    /// each in turn, on the shared tape (as in Core War), so both partners can act.
    #[serde(default, skip_serializing_if = "Schedule::is_sequential")]
    pub schedule: Schedule,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Schedule {
    #[default]
    Sequential,
    Concurrent,
}

impl Schedule {
    fn is_sequential(&self) -> bool {
        *self == Schedule::Sequential
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyInto {
    #[default]
    Any,
    Zero,
}

impl CopyInto {
    fn is_any(&self) -> bool {
        *self == CopyInto::Any
    }
}

/// Primitive library; the index is the op id. Heads and values wrap around the tape / byte.
pub const PRIMS: [&str; 17] = [
    "nop",        // data: skipped
    "h0_dec",     // h0 -= 1
    "h0_inc",     // h0 += 1
    "h1_dec",     // h1 -= 1
    "h1_inc",     // h1 += 1
    "dec",        // tape[h0] -= 1
    "inc",        // tape[h0] += 1
    "copy_01",    // tape[h1] = tape[h0]
    "copy_10",    // tape[h0] = tape[h1]
    "loop_start", // if tape[h0] == 0 jump past matching loop_end
    "loop_end",   // if tape[h0] != 0 jump back to matching loop_start
    "swap_heads", // swap h0, h1
    "h1_to_h0",   // h1 = h0
    "h0_to_ip",   // h0 = ip (self-location)
    "zero",       // tape[h0] = 0
    "halt",       // stop
    "swap",       // tape[h0] <-> tape[h1]: moves matter without duplicating it
];
const GLYPHS: [char; 17] = [' ', '<', '>', '{', '}', '-', '+', '.', ',', '[', ']', '~', '=', '@', '_', '!', '%'];

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Op {
    Nop,
    H0Dec,
    H0Inc,
    H1Dec,
    H1Inc,
    Dec,
    Inc,
    Copy01,
    Copy10,
    LoopStart,
    LoopEnd,
    SwapHeads,
    H1ToH0,
    H0ToIp,
    Zero,
    Halt,
    Swap,
}
use Op::*;
const OPS: [Op; 17] = [
    Nop, H0Dec, H0Inc, H1Dec, H1Inc, Dec, Inc, Copy01, Copy10, LoopStart, LoopEnd, SwapHeads, H1ToH0, H0ToIp, Zero, Halt,
    Swap,
];

pub fn build(cfg: &MachineCfg) -> Result<Box<dyn Machine>, String> {
    match cfg {
        MachineCfg::Head(h) => Ok(Box::new(HeadMachine::new(h)?)),
    }
}

/// The original BFF encoding from the paper.
pub fn bff() -> MachineCfg {
    let ops = [
        ("h0_dec", "<"),
        ("h0_inc", ">"),
        ("h1_dec", "{"),
        ("h1_inc", "}"),
        ("dec", "-"),
        ("inc", "+"),
        ("copy_01", "."),
        ("copy_10", ","),
        ("loop_start", "["),
        ("loop_end", "]"),
    ];
    let ops = ops.into_iter().map(|(k, v)| (k.to_string(), Symbols::Chars(v.into()))).collect();
    MachineCfg::Head(HeadCfg { ops, cost: BTreeMap::new(), copy_into: CopyInto::Any, schedule: Schedule::Sequential })
}

fn prim(name: &str) -> Result<usize, String> {
    PRIMS.iter().position(|p| *p == name).ok_or_else(|| format!("unknown primitive `{name}`; known: {}", PRIMS.join(", ")))
}

pub struct HeadMachine {
    decode: [Op; 256],
    cost: [u32; 17],
    copy_any: bool,
    concurrent: bool,
    /// +1 for loop_start bytes, -1 for loop_end bytes: bracket matching scans live code.
    bracket: [i8; 256],
}

impl HeadMachine {
    pub fn new(cfg: &HeadCfg) -> Result<Self, String> {
        let copy_any = cfg.copy_into == CopyInto::Any;
        let concurrent = cfg.schedule == Schedule::Concurrent;
        let mut m = HeadMachine { decode: [Nop; 256], cost: [1; 17], copy_any, concurrent, bracket: [0; 256] };
        for (name, syms) in &cfg.ops {
            let op = OPS[prim(name)?];
            for b in syms.bytes()? {
                if m.decode[b as usize] != Nop {
                    return Err(format!("byte {b} encodes two primitives"));
                }
                m.decode[b as usize] = op;
                m.bracket[b as usize] = match op {
                    LoopStart => 1,
                    LoopEnd => -1,
                    _ => 0,
                };
            }
        }
        for (name, &c) in &cfg.cost {
            // cost 0 would let a loop run forever on a finite budget
            if c == 0 {
                return Err(format!("cost of `{name}` must be >= 1"));
            }
            m.cost[prim(name)?] = c;
        }
        Ok(m)
    }

    /// Scan from the bracket at `ip` in direction `dir` to its partner.
    fn partner(&self, tape: &[u8], ip: usize, dir: isize) -> Option<usize> {
        let mut depth = 0i32;
        let mut j = ip as isize;
        while j >= 0 && (j as usize) < tape.len() {
            depth += self.bracket[tape[j as usize] as usize] as i32;
            if depth == 0 {
                return Some(j as usize);
            }
            j += dir;
        }
        None
    }

    fn exec<const TRACE: bool>(&self, tape: &mut [u8], budget: u32, trace: &mut Vec<Step>) -> Exec {
        let n = tape.len();
        let (mut ip, mut h0, mut h1, mut used, mut first) = (0usize, 0usize, 0usize, 0u32, 0u32);
        let mut copies = [[0u32; 2]; 2];
        let half = n / 2;
        let halt = loop {
            if ip >= n {
                break Halt::End;
            }
            let op = self.decode[tape[ip] as usize];
            let c = self.cost[op as usize];
            if budget - used < c {
                break Halt::Budget;
            }
            used += c;
            if ip < n / 2 {
                first += c;
            }
            if TRACE {
                trace.push(Step { thread: 0, op: tape[ip], ip: ip as u16, h0: h0 as u16, h1: h1 as u16, copy: None });
            }
            match op {
                Nop => {}
                H0Dec => h0 = if h0 == 0 { n - 1 } else { h0 - 1 },
                H0Inc => h0 = if h0 + 1 == n { 0 } else { h0 + 1 },
                H1Dec => h1 = if h1 == 0 { n - 1 } else { h1 - 1 },
                H1Inc => h1 = if h1 + 1 == n { 0 } else { h1 + 1 },
                Dec => tape[h0] = tape[h0].wrapping_sub(1),
                Inc => tape[h0] = tape[h0].wrapping_add(1),
                Copy01 if self.copy_any || tape[h1] == 0 => {
                    tape[h1] = tape[h0];
                    copies[(ip >= half) as usize][(h1 >= half) as usize] += 1;
                    if TRACE {
                        trace.last_mut().unwrap().copy = Some((h0 as u16, h1 as u16));
                    }
                }
                Copy10 if self.copy_any || tape[h0] == 0 => {
                    tape[h0] = tape[h1];
                    copies[(ip >= half) as usize][(h0 >= half) as usize] += 1;
                    if TRACE {
                        trace.last_mut().unwrap().copy = Some((h1 as u16, h0 as u16));
                    }
                }
                Copy01 | Copy10 => {}
                LoopStart if tape[h0] == 0 => match self.partner(tape, ip, 1) {
                    Some(j) => ip = j,
                    None => break Halt::Unmatched,
                },
                LoopEnd if tape[h0] != 0 => match self.partner(tape, ip, -1) {
                    Some(j) => ip = j,
                    None => break Halt::Unmatched,
                },
                LoopStart | LoopEnd => {}
                SwapHeads => std::mem::swap(&mut h0, &mut h1),
                H1ToH0 => h1 = h0,
                H0ToIp => h0 = ip,
                Zero => tape[h0] = 0,
                Halt => break Halt::Op,
                Swap => tape.swap(h0, h1),
            }
            ip += 1;
        };
        Exec { steps: used, first_half: first, copies, ip: ip as u16, h0: h0 as u16, h1: h1 as u16, halt }
    }

    /// Concurrent schedule: two pointers, each with its own heads, each seeing the tape as a ring
    /// that starts at its own cell (thread t's position v is tape index `(t * half + v) % n`), so
    /// the second cell's view is the first's, rotated. They take one instruction each in turn from
    /// one shared budget; a pointer stops when it walks off the end of its view or halts.
    fn exec_concurrent<const TRACE: bool>(&self, tape: &mut [u8], budget: u32, trace: &mut Vec<Step>) -> Exec {
        let n = tape.len();
        let half = n / 2;
        let at = |base: usize, v: usize| if base + v >= n { base + v - n } else { base + v };
        // per thread: ip, h0, h1 (in its own view), running
        let mut st = [[0usize; 3]; 2];
        let mut run = [true; 2];
        let (mut used, mut first) = (0u32, 0u32);
        let mut copies = [[0u32; 2]; 2];
        let mut halt = Halt::End;
        let mut t = 1;
        'outer: while run[0] || run[1] {
            t = if run[1 - t] { 1 - t } else { t };
            let base = t * half;
            let [ip, h0, h1] = &mut st[t];
            if *ip >= n {
                run[t] = false;
                continue;
            }
            let pip = at(base, *ip);
            let op = self.decode[tape[pip] as usize];
            let c = self.cost[op as usize];
            if budget - used < c {
                halt = Halt::Budget;
                break;
            }
            used += c;
            if pip < half {
                first += c;
            }
            let (p0, p1) = (at(base, *h0), at(base, *h1));
            if TRACE {
                trace.push(Step { thread: t as u8, op: tape[pip], ip: pip as u16, h0: p0 as u16, h1: p1 as u16, copy: None });
            }
            match op {
                Nop => {}
                H0Dec => *h0 = if *h0 == 0 { n - 1 } else { *h0 - 1 },
                H0Inc => *h0 = if *h0 + 1 == n { 0 } else { *h0 + 1 },
                H1Dec => *h1 = if *h1 == 0 { n - 1 } else { *h1 - 1 },
                H1Inc => *h1 = if *h1 + 1 == n { 0 } else { *h1 + 1 },
                Dec => tape[p0] = tape[p0].wrapping_sub(1),
                Inc => tape[p0] = tape[p0].wrapping_add(1),
                Copy01 if self.copy_any || tape[p1] == 0 => {
                    tape[p1] = tape[p0];
                    copies[t][(p1 >= half) as usize] += 1;
                    if TRACE {
                        trace.last_mut().unwrap().copy = Some((p0 as u16, p1 as u16));
                    }
                }
                Copy10 if self.copy_any || tape[p0] == 0 => {
                    tape[p0] = tape[p1];
                    copies[t][(p0 >= half) as usize] += 1;
                    if TRACE {
                        trace.last_mut().unwrap().copy = Some((p1 as u16, p0 as u16));
                    }
                }
                Copy01 | Copy10 => {}
                LoopStart if tape[p0] == 0 => match self.partner_in(tape, base, *ip, 1) {
                    Some(j) => *ip = j,
                    None => {
                        (run[t], halt) = (false, Halt::Unmatched);
                        continue 'outer;
                    }
                },
                LoopEnd if tape[p0] != 0 => match self.partner_in(tape, base, *ip, -1) {
                    Some(j) => *ip = j,
                    None => {
                        (run[t], halt) = (false, Halt::Unmatched);
                        continue 'outer;
                    }
                },
                LoopStart | LoopEnd => {}
                SwapHeads => std::mem::swap(h0, h1),
                H1ToH0 => *h1 = *h0,
                H0ToIp => *h0 = *ip,
                Zero => tape[p0] = 0,
                Halt => {
                    (run[t], halt) = (false, Halt::Op);
                    continue 'outer;
                }
                Swap => tape.swap(p0, p1),
            }
            *ip += 1;
        }
        let [ip, h0, h1] = st[0];
        Exec { steps: used, first_half: first, copies, ip: ip.min(n - 1) as u16, h0: h0 as u16, h1: h1 as u16, halt }
    }

    /// [`Self::partner`] in the view that starts at tape index `base`.
    fn partner_in(&self, tape: &[u8], base: usize, ip: usize, dir: isize) -> Option<usize> {
        let n = tape.len();
        let mut depth = 0i32;
        let mut j = ip as isize;
        while j >= 0 && (j as usize) < n {
            let p = (base + j as usize) % n;
            depth += self.bracket[tape[p] as usize] as i32;
            if depth == 0 {
                return Some(j as usize);
            }
            j += dir;
        }
        None
    }
}

impl Machine for HeadMachine {
    fn run(&self, tape: &mut [u8], budget: u32, trace: Option<&mut Vec<Step>>) -> Exec {
        match (trace, self.concurrent) {
            (Some(t), false) => self.exec::<true>(tape, budget, t),
            (None, false) => self.exec::<false>(tape, budget, &mut Vec::new()),
            (Some(t), true) => self.exec_concurrent::<true>(tape, budget, t),
            (None, true) => self.exec_concurrent::<false>(tape, budget, &mut Vec::new()),
        }
    }

    fn class(&self, byte: u8) -> u8 {
        self.decode[byte as usize] as u8
    }

    fn glyph(&self, byte: u8) -> char {
        match self.decode[byte as usize] {
            Nop if byte == 0 => '0',
            op => GLYPHS[op as usize],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bff_machine() -> Box<dyn Machine> {
        build(&bff()).unwrap()
    }

    /// Figure 4 of the paper: a palindromic replicator copies itself onto a zero tape.
    #[test]
    fn palindrome_replicator_copies_itself() {
        let mut prog = b"[[{.>]-]".to_vec();
        prog.resize(56, b' ');
        prog.extend_from_slice(b"]-]>.{[[");
        let mut tape = prog.clone();
        tape.resize(128, 0);
        let e = bff_machine().run(&mut tape, 1 << 13, None);
        assert_eq!(&tape[64..], &prog[..], "copy failed: {e:?}");
        assert_eq!(&tape[..64], &prog[..]);
    }

    /// Concurrent schedule: a replicator copies itself into an empty partner from either side.
    #[test]
    fn concurrent_replicator_copies_from_either_side() {
        let mut prog = b"[[{.>]-]".to_vec();
        prog.resize(56, b' ');
        prog.extend_from_slice(b"]-]>.{[[");
        let MachineCfg::Head(mut h) = bff();
        h.schedule = Schedule::Concurrent;
        let m = build(&MachineCfg::Head(h)).unwrap();
        for first in [true, false] {
            let mut tape = if first { [prog.clone(), vec![0; 64]].concat() } else { [vec![0; 64], prog.clone()].concat() };
            let e = m.run(&mut tape, 1 << 13, None);
            assert_eq!(&tape[..64], &prog[..], "first={first}: {e:?}");
            assert_eq!(&tape[64..], &prog[..], "first={first}: {e:?}");
            let (src, dst) = if first { (0, 1) } else { (1, 0) };
            assert!(e.copies[src][dst] >= 64 && e.copies[dst][src] == 0, "first={first}: {e:?}");
        }
    }

    #[test]
    fn unmatched_bracket_halts() {
        let mut tape = vec![0u8; 16];
        tape[0] = b']'; // tape[h0] = ']' != 0, so it jumps back: no partner
        assert_eq!(bff_machine().run(&mut tape, 100, None).halt, Halt::Unmatched);
    }

    #[test]
    fn budget_and_wrap() {
        // `<` from 0 wraps h0 to the end; `+` increments there; `]` loops while non-zero.
        let mut tape = b"[<+]".to_vec();
        tape.resize(8, 0);
        let e = bff_machine().run(&mut tape, 7, None);
        assert_eq!((e.halt, e.steps), (Halt::Budget, 7));
        assert_eq!((tape[7], tape[6], tape[5]), (1, 1, 0));
    }
}
