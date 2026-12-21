// SPDX-License-Identifier: AGPL-3.0-or-later
//! S-A1 polygon backend spike: bead footprints from the Orca corpus.
//! Per layer: footprint = union(stroke(bead, width)); exposed = footprint(L) - footprint(L-1);
//! inset = offset(footprint, -0.25 mm). Times and net areas per library.

use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

type Pt = [f64; 2];

#[derive(Clone)]
struct Bead {
    pts: Vec<Pt>,
    width: f64,
    closed: bool,
}

struct Layer {
    beads: Vec<Bead>,
}

fn parse(path: &str) -> Vec<Layer> {
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap()).read_to_string(&mut text).unwrap();
    let (mut x, mut y, mut width) = (0.0, 0.0, 0.5);
    let mut layers: Vec<Layer> = Vec::new();
    let mut cur: Option<Bead> = None;
    let flush = |cur: &mut Option<Bead>, layers: &mut Vec<Layer>| {
        if let Some(mut b) = cur.take() {
            if b.pts.len() >= 2 {
                let (f, l) = (b.pts[0], *b.pts.last().unwrap());
                b.closed = b.pts.len() > 3 && (f[0] - l[0]).hypot(f[1] - l[1]) < 1e-3;
                if b.closed {
                    b.pts.pop();
                }
                if let Some(layer) = layers.last_mut() {
                    layer.beads.push(b);
                }
            }
        }
    };
    for line in text.lines() {
        if line.starts_with(";LAYER_CHANGE") {
            flush(&mut cur, &mut layers);
            layers.push(Layer { beads: Vec::new() });
            continue;
        }
        if let Some(w) = line.strip_prefix(";WIDTH:") {
            flush(&mut cur, &mut layers);
            width = w.trim().parse().unwrap();
            continue;
        }
        if line.starts_with(';') {
            continue;
        }
        let code = line.split(';').next().unwrap();
        let mut it = code.split_whitespace();
        match it.next() {
            Some("G1") => {}
            Some("M73") | None => continue,
            Some(_) => {
                flush(&mut cur, &mut layers);
                continue;
            }
        }
        let (mut nx, mut ny, mut e) = (x, y, 0.0);
        for w in it {
            let v: f64 = w[1..].parse().unwrap_or(0.0);
            match &w[..1] {
                "X" => nx = v,
                "Y" => ny = v,
                "E" => e = v,
                _ => {}
            }
        }
        let moved = (nx - x).hypot(ny - y) > 0.0;
        if e > 0.0 && moved {
            cur.get_or_insert_with(|| Bead { pts: vec![[x, y]], width, closed: false }).pts.push([nx, ny]);
        } else if moved {
            flush(&mut cur, &mut layers);
        }
        x = nx;
        y = ny;
    }
    flush(&mut cur, &mut layers);
    layers.retain(|l| !l.beads.is_empty());
    layers
}

const INSET: f64 = -0.25;
const ARC_TOL_MM: f64 = 0.001; // 1 µm chord error
const NM: f64 = 1e6;

trait Backend {
    type Region: Clone;
    fn name(&self) -> &'static str;
    fn footprint(&self, beads: &[Bead]) -> Self::Region;
    fn difference(&self, a: &Self::Region, b: &Self::Region) -> Self::Region;
    fn inset(&self, a: &Self::Region) -> Self::Region;
    fn area(&self, a: &Self::Region) -> f64; // mm²
}

// ---------- clipper2-rust (pure Rust port) ----------
struct C2Rust;
impl Backend for C2Rust {
    type Region = clipper2_rust::Paths64;
    fn name(&self) -> &'static str {
        "clipper2-rust 2.0.4"
    }
    fn footprint(&self, beads: &[Bead]) -> Self::Region {
        use clipper2_rust::*;
        let mut all = Paths64::new();
        for b in beads {
            let p: Path64 = b.pts.iter().map(|q| Point64::new((q[0] * NM) as i64, (q[1] * NM) as i64)).collect();
            let et = if b.closed { EndType::Joined } else { EndType::Round };
            all.extend(inflate_paths_64(&vec![p], b.width * NM / 2.0, JoinType::Round, et, 2.0, ARC_TOL_MM * NM));
        }
        union_64(&all, &Paths64::new(), FillRule::NonZero)
    }
    fn difference(&self, a: &Self::Region, b: &Self::Region) -> Self::Region {
        clipper2_rust::difference_64(a, b, clipper2_rust::FillRule::NonZero)
    }
    fn inset(&self, a: &Self::Region) -> Self::Region {
        use clipper2_rust::*;
        inflate_paths_64(a, INSET * NM, JoinType::Round, EndType::Polygon, 2.0, ARC_TOL_MM * NM)
    }
    fn area(&self, a: &Self::Region) -> f64 {
        clipper2_rust::area_paths(a) / (NM * NM)
    }
}

// ---------- clipper2-rs (pure Rust port) ----------
struct C2Rs;
impl Backend for C2Rs {
    type Region = clipper2_rs::Paths64;
    fn name(&self) -> &'static str {
        "clipper2-rs 0.3.2"
    }
    fn footprint(&self, beads: &[Bead]) -> Self::Region {
        use clipper2_rs::*;
        let mut all = Paths64::new();
        for b in beads {
            let p: Path64 = b.pts.iter().map(|q| Point64::new((q[0] * NM) as i64, (q[1] * NM) as i64)).collect();
            let et = if b.closed { EndType::Joined } else { EndType::Round };
            all.extend(inflate_paths(&vec![p], b.width * NM / 2.0, JoinType::Round, et, 2.0, ARC_TOL_MM * NM).unwrap());
        }
        union(&all, &Paths64::new(), FillRule::NonZero).unwrap()
    }
    fn difference(&self, a: &Self::Region, b: &Self::Region) -> Self::Region {
        clipper2_rs::difference(a, b, clipper2_rs::FillRule::NonZero).unwrap()
    }
    fn inset(&self, a: &Self::Region) -> Self::Region {
        use clipper2_rs::*;
        inflate_paths(a, INSET * NM, JoinType::Round, EndType::Polygon, 2.0, ARC_TOL_MM * NM).unwrap()
    }
    fn area(&self, a: &Self::Region) -> f64 {
        clipper2_rs::area_paths(a) / (NM * NM)
    }
}

// ---------- clipper2 (FFI to C++ Clipper2) ----------
#[derive(Debug, Default, Copy, Clone, PartialEq, Hash)]
struct NanoMm;
impl clipper2::PointScaler for NanoMm {
    const MULTIPLIER: f64 = NM;
}
struct C2Ffi;
impl Backend for C2Ffi {
    type Region = clipper2::Paths<NanoMm>;
    fn name(&self) -> &'static str {
        "clipper2 0.6.1 (C++ FFI)"
    }
    fn footprint(&self, beads: &[Bead]) -> Self::Region {
        use clipper2::{EndType, JoinType, FillRule, Path, Paths, inflate_with_arc_tolerance, union};
        let mut all: Vec<Path<NanoMm>> = Vec::new();
        for b in beads {
            let p: Paths<NanoMm> = vec![b.pts.clone()].into();
            let et = if b.closed { EndType::Joined } else { EndType::Round };
            let out = inflate_with_arc_tolerance(p, b.width / 2.0, JoinType::Round, et, 2.0, ARC_TOL_MM);
            all.extend(Vec::<Path<NanoMm>>::from(out));
        }
        union(Paths::new(all), Paths::<NanoMm>::default(), FillRule::NonZero).unwrap()
    }
    fn difference(&self, a: &Self::Region, b: &Self::Region) -> Self::Region {
        clipper2::difference(a.clone(), b.clone(), clipper2::FillRule::NonZero).unwrap()
    }
    fn inset(&self, a: &Self::Region) -> Self::Region {
        use clipper2::*;
        inflate_with_arc_tolerance(a.clone(), INSET, JoinType::Round, EndType::Polygon, 2.0, ARC_TOL_MM)
    }
    fn area(&self, a: &Self::Region) -> f64 {
        a.signed_area()
    }
}

// ---------- i_overlay (pure Rust) ----------
struct IOverlay;
type Shapes = Vec<Vec<Vec<Pt>>>;
// Round join/cap angle step for <= 1 µm chord error on a 0.25 mm radius: sqrt(8e/R).
fn io_angle(r: f64) -> f64 {
    (8.0 * ARC_TOL_MM / r).sqrt()
}
impl Backend for IOverlay {
    type Region = Shapes;
    fn name(&self) -> &'static str {
        "i_overlay 9.4.0"
    }
    fn footprint(&self, beads: &[Bead]) -> Self::Region {
        use i_overlay::core::fill_rule::FillRule;
        use i_overlay::core::overlay_rule::OverlayRule;
        use i_overlay::float::single::SingleFloatOverlay;
        use i_overlay::mesh::float::stroke::offset::StrokeOffset;
        use i_overlay::mesh::float::style::{LineCap, LineJoin, StrokeStyle};
        let mut all: Shapes = Vec::new();
        for b in beads {
            let a = io_angle(b.width / 2.0);
            let style = StrokeStyle::new(b.width)
                .line_join(LineJoin::Round(a))
                .start_cap(LineCap::Round(a))
                .end_cap(LineCap::Round(a));
            all.extend(b.pts.stroke(style, b.closed));
        }
        let empty: Shapes = Vec::new();
        all.overlay(&empty, OverlayRule::Subject, FillRule::NonZero)
    }
    fn difference(&self, a: &Self::Region, b: &Self::Region) -> Self::Region {
        use i_overlay::core::fill_rule::FillRule;
        use i_overlay::core::overlay_rule::OverlayRule;
        use i_overlay::float::single::SingleFloatOverlay;
        a.overlay(b, OverlayRule::Difference, FillRule::NonZero)
    }
    fn inset(&self, a: &Self::Region) -> Self::Region {
        use i_overlay::mesh::float::outline::offset::OutlineOffset;
        use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};
        a.outline(&OutlineStyle::new(INSET).line_join(LineJoin::Round(io_angle(-INSET))))
    }
    fn area(&self, a: &Self::Region) -> f64 {
        a.iter().flatten().map(|c| shoelace(c)).sum()
    }
}

fn shoelace(c: &[Pt]) -> f64 {
    let n = c.len();
    (0..n).map(|i| { let (p, q) = (c[i], c[(i + 1) % n]); p[0] * q[1] - q[0] * p[1] }).sum::<f64>() / 2.0
}

#[derive(Default, Debug)]
struct Result_ {
    t_foot: Duration,
    t_diff: Duration,
    t_inset: Duration,
    a_foot: f64,
    a_diff: f64,
    a_inset: f64,
    panics: usize,
}

fn run<B: Backend>(b: &B, layers: &[Layer], reps: usize) -> Result_ {
    let mut r = Result_::default();
    for rep in 0..reps {
        let mut prev: Option<B::Region> = None;
        for layer in layers {
            let t = Instant::now();
            let f = match catch_unwind(AssertUnwindSafe(|| b.footprint(&layer.beads))) {
                Ok(f) => f,
                Err(_) => { r.panics += 1; prev = None; continue; }
            };
            r.t_foot += t.elapsed();
            if let Some(p) = &prev {
                let t = Instant::now();
                match catch_unwind(AssertUnwindSafe(|| b.difference(&f, p))) {
                    Ok(d) => { r.t_diff += t.elapsed(); if rep == 0 { r.a_diff += b.area(&d).abs(); } }
                    Err(_) => r.panics += 1,
                }
            }
            let t = Instant::now();
            match catch_unwind(AssertUnwindSafe(|| b.inset(&f))) {
                Ok(i) => { r.t_inset += t.elapsed(); if rep == 0 { r.a_inset += b.area(&i).abs(); } }
                Err(_) => r.panics += 1,
            }
            if rep == 0 { r.a_foot += b.area(&f).abs(); }
            prev = Some(f);
        }
    }
    let d = reps as u32;
    r.t_foot /= d;
    r.t_diff /= d;
    r.t_inset /= d;
    r
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let dir = std::env::args().nth(1).expect("corpus gcode dir");
    if dir == "stress" { stress(); return; }
    let reps: usize = std::env::args().nth(2).map_or(3, |s| s.parse().unwrap());
    let files = ["square-20-classic", "cylinder-d20-classic", "wavy-star-classic", "wavy-star-arachne", "cone-45-classic", "wedge-arachne"];
    println!("| case | library | footprint ms | diff ms | inset ms | footprint mm² | exposed mm² | inset mm² | panics |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for f in files {
        let layers = parse(&format!("{dir}/{f}.gcode.gz"));
        let beads: usize = layers.iter().map(|l| l.beads.len()).sum();
        let verts: usize = layers.iter().flat_map(|l| &l.beads).map(|b| b.pts.len()).sum();
        eprintln!("{f}: {} layers, {beads} beads, {verts} vertices", layers.len());
        macro_rules! row { ($b:expr) => {{
            let r = run(&$b, &layers, reps);
            println!("| {f} | {} | {:.1} | {:.1} | {:.1} | {:.3} | {:.3} | {:.3} | {} |", $b.name(),
                r.t_foot.as_secs_f64() * 1e3, r.t_diff.as_secs_f64() * 1e3, r.t_inset.as_secs_f64() * 1e3,
                r.a_foot, r.a_diff, r.a_inset, r.panics);
        }}}
        row!(C2Rust);
        row!(C2Rs);
        row!(C2Ffi);
        row!(IOverlay);
    }
}

// ---------- adversarial stress ----------
struct Lcg(u64);
impl Lcg {
    fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Union of closed polygons given as zero-width "beads" is not expressible through the
/// stroke API, so the stress cases use strokes (open and closed) plus difference/inset.
fn stress_cases() -> Vec<(String, Vec<Bead>, Vec<Bead>)> {
    let mut rng = Lcg(0x5eed);
    let mut cases = Vec::new();
    // 1. self-intersecting random stars, stroked as closed loops, 150 mm from origin
    for k in 0..40 {
        let mut a = Vec::new();
        let mut b = Vec::new();
        for j in 0..12 {
            let (cx, cy) = (150.0 + rng.f() * 10.0, 150.0 + rng.f() * 10.0);
            let n = 5 + (rng.f() * 40.0) as usize;
            let pts: Vec<Pt> = (0..n).map(|_| { let t = rng.f() * std::f64::consts::TAU; let r = 0.5 + rng.f() * 5.0; [cx + r * t.cos(), cy + r * t.sin()] }).collect();
            let bead = Bead { pts, width: 0.2 + rng.f() * 0.6, closed: true };
            if j % 2 == 0 { a.push(bead) } else { b.push(bead) }
        }
        cases.push((format!("stars-{k}"), a, b));
    }
    // 2. near-coincident loops: the same square repeated with 1 nm shifts
    for k in 0..10 {
        let s = 10.0 + k as f64;
        let mk = |d: f64| Bead { pts: vec![[100.0 + d, 100.0], [100.0 + s + d, 100.0], [100.0 + s + d, 100.0 + s], [100.0 + d, 100.0 + s]], width: 0.5, closed: true };
        let a: Vec<Bead> = (0..20).map(|i| mk(i as f64 * 1e-6)).collect();
        let b: Vec<Bead> = (0..20).map(|i| mk(i as f64 * 1e-6 + 0.25)).collect();
        cases.push((format!("coincident-{k}"), a, b));
    }
    // 3. retracing zigzags with 180° reversals, duplicate points and 2 µm segments
    for k in 0..20 {
        let mut pts = vec![[50.0, 50.0]];
        for i in 0..60 {
            let last = *pts.last().unwrap();
            let step = match i % 5 { 0 => 0.0, 1 => 0.002, _ => rng.f() * 3.0 };
            let dir = if i % 7 == 0 { std::f64::consts::PI } else { rng.f() * std::f64::consts::TAU };
            pts.push([last[0] + step * dir.cos(), last[1] + step * dir.sin()]);
            if i % 3 == 0 { pts.push(last); } // go straight back
        }
        let a = vec![Bead { pts: pts.clone(), width: 0.45, closed: false }];
        let b = vec![Bead { pts: pts.iter().map(|p| [p[0] + 0.1, p[1]]).collect(), width: 0.45, closed: false }];
        cases.push((format!("zigzag-{k}"), a, b));
    }
    cases
}

fn stress_one<B: Backend>(b: &B, a: &[Bead], c: &[Bead]) -> Option<[f64; 3]> {
    catch_unwind(AssertUnwindSafe(|| {
        let fa = b.footprint(a);
        let fc = b.footprint(c);
        let d = b.difference(&fa, &fc);
        let i = b.inset(&fa);
        [b.area(&fa).abs(), b.area(&d).abs(), b.area(&i).abs()]
    }))
    .ok()
}

pub fn stress() {
    let cases = stress_cases();
    let names = ["clipper2-rust", "clipper2-rs", "clipper2 FFI", "i_overlay"];
    let mut worst = [[0.0f64; 3]; 4];
    let mut worst_case = [String::new(), String::new(), String::new(), String::new()];
    let mut fails = [0usize; 4];
    for (name, a, c) in &cases {
        let r = [stress_one(&C2Rust, a, c), stress_one(&C2Rs, a, c), stress_one(&C2Ffi, a, c), stress_one(&IOverlay, a, c)];
        let Some(reference) = r[2] else { eprintln!("{name}: reference failed"); continue };
        for (lib, res) in r.iter().enumerate() {
            match res {
                None => { fails[lib] += 1; eprintln!("{name}: {} panicked", names[lib]); }
                Some(v) => for k in 0..3 {
                    // absolute error in mm², relative to the footprint area
                    let e = (v[k] - reference[k]).abs() / reference[0].max(1e-9);
                    if e > worst[lib][k] { worst[lib][k] = e; worst_case[lib] = name.clone(); }
                },
            }
        }
    }
    println!("\n{} stress cases. Max |area - C++ Clipper2| / footprint area:", cases.len());
    println!("| library | footprint | difference | inset | panics | worst case |\n|---|---|---|---|---|---|");
    for lib in 0..4 {
        println!("| {} | {:.1e} | {:.1e} | {:.1e} | {} | {} |", names[lib], worst[lib][0], worst[lib][1], worst[lib][2], fails[lib], worst_case[lib]);
    }
}
