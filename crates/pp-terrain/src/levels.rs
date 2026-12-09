//! Relative levels of the contours (`LevelSolver.cs`). Batch B (Fable).
//!
//! The network gives the faces between contours; slope ticks, closed contours, continuity and index
//! contours decide on which side of each contour the ground is lower. Levels are propagated from face to
//! face; form lines get half levels.

use std::collections::VecDeque;

use geo::Area;

use crate::layers::{ExtractedLayers, TerrainLine, TerrainPoint};
use crate::network::{ContourChain, ContourNetwork};
use crate::roles::SymbolRole;

/// Marks a face without a level (`LevelSolution.NoLevel`).
pub const NO_LEVEL: i32 = i32::MIN;

/// Options of the level solver (`LevelOptions`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelOptions {
    /// Every n-th contour is an index contour.
    pub index_every: i32,
    /// Largest distance from a slope tick to its contour, in mm.
    pub tick_tolerance_mm: f64,
    /// Largest gap between two contour ends that is bridged, in mm.
    pub gap_tolerance_mm: f64,
}

impl Default for LevelOptions {
    /// The defaults of the C# code: index every 5, tick tolerance 0.4 mm, gap tolerance 2 mm.
    fn default() -> Self {
        LevelOptions { index_every: 5, tick_tolerance_mm: 0.4, gap_tolerance_mm: 2.0 }
    }
}

/// How the level of a contour was obtained (`LevelStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelStatus {
    /// The level follows from evidence.
    Resolved,
    /// The level was guessed; the contour could be one interval off, with everything beyond it.
    Ambiguous,
    /// The contour is interrupted inside the map and separates nothing; it has no level.
    Interrupted,
    /// The evidence around the contour is contradictory.
    Contradiction,
}

impl LevelStatus {
    /// Name of the status as written by the C# code.
    pub fn as_str(&self) -> &'static str {
        match self {
            LevelStatus::Resolved => "Resolved",
            LevelStatus::Ambiguous => "Ambiguous",
            LevelStatus::Interrupted => "Interrupted",
            LevelStatus::Contradiction => "Contradiction",
        }
    }
}

/// The level found for one chain of the network (`ChainLevel`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChainLevel {
    /// Index of the chain in `LevelSolution::network.chains`.
    pub chain: usize,
    /// True if the chain has a level.
    pub has_level: bool,
    /// The relative level, in contour intervals (meaningful if `has_level`).
    pub level: i32,
    /// How the level was obtained.
    pub status: LevelStatus,
    /// The evidence that decided the low side (for example "ticks", "closed", "neighbours", "continuity", "index", "guess", or "").
    pub evidence: String,
    /// Number of ticks pointing to the left of the chain.
    pub ticks_left: i32,
    /// Number of ticks pointing to the right of the chain.
    pub ticks_right: i32,
    /// Which side is lower: +1 left, -1 right, 0 unknown.
    pub low_side: i32,
    /// Index of the connected group of faces of the chain, or -1.
    pub component: i32,
    /// True if the chain is an index contour whose level does not fit the index interval.
    pub index_violation: bool,
    /// True if the index convention overrode the other evidence.
    pub convention_overridden: bool,
}

/// The level of one form line (`FormLineLevel`).
#[derive(Debug, Clone, PartialEq)]
pub struct FormLineLevel {
    /// The form line.
    pub line: TerrainLine,
    /// True if the form line has a level.
    pub has_level: bool,
    /// The level, in contour intervals (a half level).
    pub level: f64,
    /// The face that contains the form line, or -1.
    pub face: i32,
}

/// The chain a slope tick belongs to (`TickAssignment`).
#[derive(Debug, Clone, PartialEq)]
pub struct TickAssignment {
    /// The slope tick.
    pub tick: TerrainPoint,
    /// Index of the chain, or -1.
    pub chain_index: i32,
    /// True if the tick lies on a form line.
    pub on_form_line: bool,
    /// Distance from the tick to the line, in mm.
    pub distance_mm: f64,
    /// True if the tick points to the left of the chain.
    pub points_left: bool,
    /// True if the tick agrees with the levels.
    pub agrees: bool,
}

/// The levels of a contour network (`LevelSolution`).
#[derive(Debug, Clone)]
pub struct LevelSolution {
    /// The network.
    pub network: ContourNetwork,
    /// The level of each chain, in chain order.
    pub chains: Vec<ChainLevel>,
    /// The level of each form line, in the order of the contour layer.
    pub form_lines: Vec<FormLineLevel>,
    /// The assignment of each slope tick, in the order of the tick layer.
    pub ticks: Vec<TickAssignment>,
    /// The level of each face, or `NO_LEVEL`.
    pub face_level: Vec<i32>,
    /// The component of each face, or -1.
    pub face_component: Vec<i32>,
    /// Number of chains of each component.
    pub component_chain_counts: Vec<i32>,
    /// Number of chains whose low side was decided by the index contours.
    pub decided_by_index: i32,
    /// The separating chains around each face (empty for faces without any).
    pub chains_of_face: Vec<Vec<usize>>,
    /// The faces where levelling starts, largest first.
    pub start_order: Vec<usize>,
    /// Number of chains whose ticks point to both sides.
    pub tick_conflicts: i32,
    /// Number of index chains that have a level.
    pub index_chains: i32,
    /// Number of index chains whose level does not fit the index interval.
    pub index_violations: i32,
    /// Number of normal chains at a level of the index interval.
    pub normal_at_index_level: i32,
}

/// Evidence of a chain whose low side was decided by its slope ticks.
const EVIDENCE_TICKS: &str = "ticks";
/// Evidence of a closed chain without ticks, taken as a hill.
const EVIDENCE_CLOSED: &str = "closed";
/// Evidence of a chain decided by the levels of the faces on both sides.
const EVIDENCE_NEIGHBOURS: &str = "neighbours";
/// Evidence of a chain decided by slope continuity.
const EVIDENCE_CONTINUITY: &str = "continuity";
/// Evidence of a chain decided by a guess.
const EVIDENCE_GUESS: &str = "guess";
/// Evidence of a chain decided by the index contours.
const EVIDENCE_INDEX: &str = "index";

/// Builds the contour network and solves the levels (`LevelSolver.Solve`).
pub fn solve(layers: &ExtractedLayers, options: &LevelOptions) -> LevelSolution {
    let network = ContourNetwork::build(&layers.contours, layers.map_bounds, options.gap_tolerance_mm);
    let chains = network
        .chains
        .iter()
        .map(|chain| ChainLevel {
            chain: chain.index,
            has_level: false,
            level: 0,
            status: LevelStatus::Resolved,
            evidence: String::new(),
            ticks_left: 0,
            ticks_right: 0,
            low_side: 0,
            component: -1,
            index_violation: false,
            convention_overridden: false,
        })
        .collect();
    let mut solution = LevelSolution {
        network,
        chains,
        form_lines: Vec::new(),
        ticks: Vec::new(),
        face_level: Vec::new(),
        face_component: Vec::new(),
        component_chain_counts: Vec::new(),
        decided_by_index: 0,
        chains_of_face: Vec::new(),
        start_order: Vec::new(),
        tick_conflicts: 0,
        index_chains: 0,
        index_violations: 0,
        normal_at_index_level: 0,
    };

    assign_ticks(&mut solution, layers, options);
    decide_low_sides(&mut solution);
    propagate(&mut solution);
    improve_with_index_contours(&mut solution, options);
    align_to_index_contours(&mut solution, options);
    finish_chains(&mut solution, options);
    level_form_lines(&mut solution, layers);
    solution
}

/// Converts a face index of a separating chain (never negative) to an index into the face tables.
/// A negative index, which the callers exclude, maps to 0.
fn face_index(face: i32) -> usize {
    usize::try_from(face).unwrap_or(0)
}

/// The faces on the left and on the right of a separating chain, as indices into the face tables.
fn faces_of(chain: &ContourChain) -> (usize, usize) {
    (face_index(chain.face_left), face_index(chain.face_right))
}

/// Finds the chain each slope tick belongs to and the side it points to (`AssignTicks`).
fn assign_ticks(solution: &mut LevelSolution, layers: &ExtractedLayers, options: &LevelOptions) {
    for tick in &layers.ticks {
        let (px, py) = (f64::from(tick.location[0]), f64::from(tick.location[1]));

        // The first nearest segment wins, in chain order and then in segment order.
        let mut best_distance = f64::MAX;
        let mut best: Option<(usize, usize)> = None;
        for (chain_index, chain) in solution.network.chains.iter().enumerate() {
            for (segment, pair) in chain.points.windows(2).enumerate() {
                let distance = distance_to_segment(px, py, pair[0].x, pair[0].y, pair[1].x, pair[1].y);
                if distance < best_distance {
                    best_distance = distance;
                    best = Some((chain_index, segment));
                }
            }
        }

        let mut form_distance = f64::MAX;
        for line in layers.contours.iter().filter(|line| line.role == SymbolRole::FormLine) {
            for pair in line.points.windows(2) {
                let (ax, ay) = (f64::from(pair[0][0]), f64::from(pair[0][1]));
                let (bx, by) = (f64::from(pair[1][0]), f64::from(pair[1][1]));
                form_distance = form_distance.min(distance_to_segment(px, py, ax, ay, bx, by));
            }
        }

        let mut assignment = TickAssignment {
            tick: tick.clone(),
            chain_index: -1,
            on_form_line: false,
            distance_mm: best_distance.min(form_distance),
            points_left: false,
            agrees: false,
        };

        if form_distance < best_distance {
            assignment.on_form_line = form_distance <= options.tick_tolerance_mm;
        } else if let Some((chain_index, segment)) = best
            && best_distance <= options.tick_tolerance_mm
            && !(tick.direction_x == 0.0 && tick.direction_y == 0.0)
        {
            let points = &solution.network.chains[chain_index].points;
            let (a, b) = (points[segment], points[segment + 1]);
            let cross = (b.x - a.x) * tick.direction_y - (b.y - a.y) * tick.direction_x;
            if cross != 0.0 {
                assignment.chain_index = i32::try_from(chain_index).unwrap_or(-1);
                assignment.points_left = cross > 0.0;
                if assignment.points_left {
                    solution.chains[chain_index].ticks_left += 1;
                } else {
                    solution.chains[chain_index].ticks_right += 1;
                }
            }
        }
        solution.ticks.push(assignment);
    }
}

/// Distance from the point p to the segment a b (`DistanceToSegment`), with the operations in the
/// order of the C# code so that the result is the same to the last bit.
fn distance_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let (dx, dy) = (bx - ax, by - ay);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= 0.0 { 0.0 } else { ((px - ax) * dx + (py - ay) * dy) / length_squared };
    let t = 0.0_f64.max(1.0_f64.min(t));
    let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
    (qx * qx + qy * qy).sqrt()
}

/// Decides the lower side of each chain from its ticks, or from the closed-contour convention
/// (`DecideLowSides`).
fn decide_low_sides(solution: &mut LevelSolution) {
    for (level, chain) in solution.chains.iter_mut().zip(&solution.network.chains) {
        if level.ticks_left > 0 && level.ticks_right > 0 {
            solution.tick_conflicts += 1;
        }

        if level.ticks_left != level.ticks_right {
            level.low_side = if level.ticks_left > level.ticks_right { 1 } else { -1 };
            level.evidence = EVIDENCE_TICKS.to_string();
        } else if chain.closed {
            // Counterclockwise: the inside is on the left, and the inside is higher, so the right is lower.
            level.low_side = if chain.signed_area() > 0.0 { -1 } else { 1 };
            level.evidence = EVIDENCE_CLOSED.to_string();
        }
    }
}

/// True if the given face is on the lower side of a chain whose lower side is known (`IsLowFace`).
fn is_low_face(low_side: i32, chain: &ContourChain, face: usize) -> bool {
    let (left, right) = faces_of(chain);
    if low_side > 0 { face == left } else { face == right }
}

/// The face beyond a chain, seen from one of its two faces.
fn other_face(chain: &ContourChain, face: usize) -> usize {
    let (left, right) = faces_of(chain);
    if left == face { right } else { left }
}

/// Gives a base level to every face that touches a separating chain, group by group (`Propagate`).
fn propagate(solution: &mut LevelSolution) {
    let face_count = solution.network.faces.len();
    solution.face_level = vec![NO_LEVEL; face_count];
    solution.face_component = vec![-1; face_count];

    let mut chains_of_face: Vec<Vec<usize>> = vec![Vec::new(); face_count];
    for (index, chain) in solution.network.chains.iter().enumerate() {
        if !chain.separates() {
            solution.chains[index].status = LevelStatus::Interrupted;
            continue;
        }
        let (left, right) = faces_of(chain);
        chains_of_face[left].push(index);
        chains_of_face[right].push(index);
    }

    // Start each group at its largest face, so that the main group starts at the open ground of the map.
    // The C# sort is unstable, so the order of faces with exactly the same area is not defined there;
    // here such ties go to the smaller face index, which makes the order deterministic.
    let areas: Vec<f64> = solution.network.faces.iter().map(Area::unsigned_area).collect();
    let mut order: Vec<usize> = (0..face_count).filter(|&face| !chains_of_face[face].is_empty()).collect();
    order.sort_by(|&a, &b| areas[b].total_cmp(&areas[a]).then(a.cmp(&b)));

    solution.chains_of_face = chains_of_face;
    solution.start_order = order.clone();

    // settled: the chain needs no further decision.
    let mut settled = vec![false; solution.chains.len()];
    let mut component = 0_i32;
    for &start in &order {
        if solution.face_level[start] != NO_LEVEL {
            continue;
        }

        solution.face_level[start] = 0;
        solution.face_component[start] = component;
        let mut queue: VecDeque<usize> = VecDeque::new();
        queue.push_back(start);

        loop {
            while let Some(face) = queue.pop_front() {
                for &chain_index in &solution.chains_of_face[face] {
                    let low_side = solution.chains[chain_index].low_side;
                    if low_side == 0 {
                        continue;
                    }
                    let chain = &solution.network.chains[chain_index];
                    let other = other_face(chain, face);
                    let expected = solution.face_level[face] + if is_low_face(low_side, chain, other) { -1 } else { 1 };
                    if solution.face_level[other] == NO_LEVEL {
                        solution.face_level[other] = expected;
                        solution.face_component[other] = component;
                        queue.push_back(other);
                    } else if solution.face_level[other] != expected {
                        solution.chains[chain_index].status = LevelStatus::Contradiction;
                    }
                    settled[chain_index] = true;
                }
            }

            if !decide_one_undecided_chain(solution, &mut settled, component, &mut queue) {
                break;
            }
        }

        component += 1;
    }

    solution.component_chain_counts = vec![0; usize::try_from(component).unwrap_or(0)];
    for (level, chain) in solution.chains.iter_mut().zip(&solution.network.chains) {
        if !chain.separates() {
            continue;
        }
        let face_component = solution.face_component[face_index(chain.face_left)];
        if let Ok(slot) = usize::try_from(face_component) {
            level.component = face_component;
            solution.component_chain_counts[slot] += 1;
        }
    }
}

/// Decides the lower side of one chain that has no direct evidence, in the group being solved. Chains
/// with levelled faces on both sides come first, then chains where slope continuity is decisive, then a
/// guess. Returns false if no undecided chain touches the group (`DecideOneUndecidedChain`).
fn decide_one_undecided_chain(
    solution: &mut LevelSolution,
    settled: &mut [bool],
    component: i32,
    queue: &mut VecDeque<usize>,
) -> bool {
    // (chain, low side, known face) of the first chain decided by continuity, and (chain, known face)
    // of the first chain that can only be guessed.
    let mut decisive: Option<(usize, i32, usize)> = None;
    let mut guess: Option<(usize, usize)> = None;

    for (index, chain) in solution.network.chains.iter().enumerate() {
        if settled[index] || solution.chains[index].low_side != 0 || !chain.separates() {
            continue;
        }
        let (left, right) = faces_of(chain);
        let left_known = solution.face_component[left] == component;
        let right_known = solution.face_component[right] == component;
        if !left_known && !right_known {
            continue;
        }

        if left_known && right_known {
            let difference = solution.face_level[left] - solution.face_level[right];
            settled[index] = true;
            let level = &mut solution.chains[index];
            if difference == 1 || difference == -1 {
                level.low_side = if difference < 0 { 1 } else { -1 };
                level.evidence = EVIDENCE_NEIGHBOURS.to_string();
            } else {
                level.status = LevelStatus::Contradiction;
            }
            return true;
        }

        let known = if left_known { left } else { right };
        let (mut above, mut below) = (0, 0);
        for &other_index in &solution.chains_of_face[known] {
            let other_low = solution.chains[other_index].low_side;
            if other_index == index || other_low == 0 {
                continue;
            }
            if is_low_face(other_low, &solution.network.chains[other_index], known) {
                above += 1;
            } else {
                below += 1;
            }
        }

        if decisive.is_none() && above > 0 && below == 0 {
            // The face has higher ground on its other sides: this chain is its lower edge, so the face
            // is the higher side of the chain.
            decisive = Some((index, if known == left { -1 } else { 1 }, known));
        } else if decisive.is_none() && below > 0 && above == 0 {
            decisive = Some((index, if known == left { 1 } else { -1 }, known));
        } else if guess.is_none() {
            guess = Some((index, known));
        }
    }

    // Processing the known face again applies the new decision to the face beyond the chain.
    if let Some((index, low_side, face)) = decisive {
        let level = &mut solution.chains[index];
        level.low_side = low_side;
        level.evidence = EVIDENCE_CONTINUITY.to_string();
        queue.push_back(face);
        true
    } else if let Some((index, face)) = guess {
        // Nothing says which way the ground goes: take the unknown side as lower, and say it is a guess.
        let (left, _) = faces_of(&solution.network.chains[index]);
        let level = &mut solution.chains[index];
        level.low_side = if face == left { -1 } else { 1 };
        level.evidence = EVIDENCE_GUESS.to_string();
        level.status = LevelStatus::Ambiguous;
        queue.push_back(face);
        true
    } else {
        false
    }
}

/// Recomputes the base level of every face from the lower sides already decided for the chains
/// (`Relevel`).
fn relevel(solution: &mut LevelSolution) {
    solution.face_level.fill(NO_LEVEL);

    let mut queue: VecDeque<usize> = VecDeque::new();
    for &start in &solution.start_order {
        if solution.face_level[start] != NO_LEVEL {
            continue;
        }
        solution.face_level[start] = 0;
        queue.push_back(start);
        while let Some(face) = queue.pop_front() {
            for &chain_index in &solution.chains_of_face[face] {
                let low_side = solution.chains[chain_index].low_side;
                if low_side == 0 {
                    continue;
                }
                let chain = &solution.network.chains[chain_index];
                let other = other_face(chain, face);
                if solution.face_level[other] == NO_LEVEL {
                    solution.face_level[other] =
                        solution.face_level[face] + if is_low_face(low_side, chain, other) { -1 } else { 1 };
                    queue.push_back(other);
                }
            }
        }
    }
}

/// The level of a separating chain from the levels of its two faces: the larger of the two.
fn level_from_faces(solution: &LevelSolution, chain: &ContourChain) -> i32 {
    let (left, right) = faces_of(chain);
    solution.face_level[left].max(solution.face_level[right])
}

/// The residue of a level modulo the index interval, from 0 to interval - 1. The C# code writes
/// `((level % interval) + interval) % interval`, which for a positive interval is the Euclidean
/// remainder.
fn residue_of(level: i32, interval: i32) -> usize {
    usize::try_from(level.rem_euclid(interval)).unwrap_or(0)
}

/// Counts the index chains whose level differs, modulo the index interval, from the most common value
/// in their group (`CountIndexMisfits`).
fn count_index_misfits(solution: &LevelSolution, interval: i32) -> i32 {
    let components = solution.component_chain_counts.len();
    let width = usize::try_from(interval).unwrap_or(1);
    let mut votes = vec![0_i32; components * width];
    let mut total = vec![0_i32; components];
    for (level, chain) in solution.chains.iter().zip(&solution.network.chains) {
        let Ok(component) = usize::try_from(level.component) else { continue };
        if level.low_side == 0 || chain.role != SymbolRole::IndexContour {
            continue;
        }
        let chain_level = level_from_faces(solution, chain);
        votes[component * width + residue_of(chain_level, interval)] += 1;
        total[component] += 1;
    }

    let mut misfits = 0;
    for (component, count) in total.iter().enumerate() {
        let best = votes[component * width..(component + 1) * width].iter().copied().max().unwrap_or(0);
        misfits += count - best;
    }
    misfits
}

/// Reverses the lower side of the given chains, without recomputing the levels.
fn reverse(solution: &mut LevelSolution, chains: &[usize]) {
    for &index in chains {
        solution.chains[index].low_side = -solution.chains[index].low_side;
    }
}

/// Reverses the lower side of the given chains, recomputes the levels and counts the index misfits.
fn misfits_with_reversed(solution: &mut LevelSolution, chains: &[usize], interval: i32) -> i32 {
    reverse(solution, chains);
    relevel(solution);
    count_index_misfits(solution, interval)
}

/// Uses the index contours to decide chains that have no direct evidence. Reversing the lower side of
/// a chain moves everything beyond it by two levels, so a wrong guess shows up as index contours that
/// do not fit the index interval. Chains decided by a guess or by slope continuity are reversed, one at
/// a time and then in pairs, whenever that makes more index contours fit. Chains decided by ticks or by
/// the closed-contour convention are never changed (`ImproveWithIndexContours`).
fn improve_with_index_contours(solution: &mut LevelSolution, options: &LevelOptions) {
    let interval = options.index_every.max(1);
    if interval < 2 {
        return;
    }

    let weak: Vec<usize> = (0..solution.chains.len())
        .filter(|&index| {
            let level = &solution.chains[index];
            level.low_side != 0
                && solution.network.chains[index].separates()
                && (level.evidence == EVIDENCE_GUESS || level.evidence == EVIDENCE_CONTINUITY)
        })
        .collect();

    let mut best = count_index_misfits(solution, interval);
    let mut improved = true;
    while improved && best > 0 {
        improved = false;

        for &index in &weak {
            let misfits = misfits_with_reversed(solution, &[index], interval);
            if misfits < best {
                best = misfits;
                mark_decided_by_index(solution, index);
                improved = true;
            } else {
                reverse(solution, &[index]);
            }
        }

        if improved {
            continue;
        }

        'pairs: for i in 0..weak.len() {
            for j in i + 1..weak.len() {
                let pair = [weak[i], weak[j]];
                let misfits = misfits_with_reversed(solution, &pair, interval);
                if misfits < best {
                    best = misfits;
                    mark_decided_by_index(solution, pair[0]);
                    mark_decided_by_index(solution, pair[1]);
                    improved = true;
                    break 'pairs;
                }
                reverse(solution, &pair);
            }
        }
    }

    // A closed index contour without ticks that does not fit as a hill, but fits as a depression, is
    // taken as a depression: an index contour cannot be one level above the index level. It stays
    // flagged for review.
    for index in 0..solution.chains.len() {
        if best == 0 {
            break;
        }
        let chain = &solution.network.chains[index];
        if solution.chains[index].evidence != EVIDENCE_CLOSED
            || chain.role != SymbolRole::IndexContour
            || !chain.separates()
        {
            continue;
        }
        let misfits = misfits_with_reversed(solution, &[index], interval);
        if misfits < best {
            best = misfits;
            mark_decided_by_index(solution, index);
            solution.chains[index].convention_overridden = true;
        } else {
            reverse(solution, &[index]);
        }
    }

    // A guess that the index contours would contradict if it were reversed is no longer a guess.
    for &index in &weak {
        if solution.chains[index].evidence == EVIDENCE_INDEX {
            continue;
        }
        let misfits = misfits_with_reversed(solution, &[index], interval);
        reverse(solution, &[index]);
        if misfits > best {
            mark_decided_by_index(solution, index);
        }
    }

    relevel(solution);
}

/// Records that the lower side of a chain was decided by the index contours (`MarkDecidedByIndex`).
fn mark_decided_by_index(solution: &mut LevelSolution, index: usize) {
    let level = &mut solution.chains[index];
    if level.evidence != EVIDENCE_INDEX {
        solution.decided_by_index += 1;
    }
    level.evidence = EVIDENCE_INDEX.to_string();
    level.status = LevelStatus::Resolved;
}

/// Shifts the levels of each group so that its index contours fall on multiples of the index
/// interval, as far as they agree with each other (`AlignToIndexContours`).
fn align_to_index_contours(solution: &mut LevelSolution, options: &LevelOptions) {
    let interval = options.index_every.max(1);
    let width = usize::try_from(interval).unwrap_or(1);
    let components = solution.component_chain_counts.len();
    let mut shift = vec![0_i32; components];

    for (component, slot) in shift.iter_mut().enumerate() {
        let mut votes = vec![0_i32; width];
        for (level, chain) in solution.chains.iter().zip(&solution.network.chains) {
            if usize::try_from(level.component) != Ok(component)
                || chain.role != SymbolRole::IndexContour
                || level.status == LevelStatus::Contradiction
            {
                continue;
            }
            votes[residue_of(level_from_faces(solution, chain), interval)] += 1;
        }
        // The first residue with most votes wins.
        let mut best = 0;
        for residue in 1..width {
            if votes[residue] > votes[best] {
                best = residue;
            }
        }
        *slot = i32::try_from(best).unwrap_or(0);
    }

    for (level, &component) in solution.face_level.iter_mut().zip(&solution.face_component) {
        if let Ok(component) = usize::try_from(component) {
            *level -= shift[component];
        }
    }
}

/// Sets the level of each chain from the levels of its faces, and checks index contours and ticks
/// (`FinishChains`).
fn finish_chains(solution: &mut LevelSolution, options: &LevelOptions) {
    let interval = options.index_every.max(1);

    for (level, chain) in solution.chains.iter_mut().zip(&solution.network.chains) {
        if !chain.separates() || level.component < 0 {
            continue;
        }
        let (left, right) = faces_of(chain);
        let (left, right) = (solution.face_level[left], solution.face_level[right]);
        if left == NO_LEVEL || right == NO_LEVEL {
            continue;
        }
        level.level = left.max(right);
        level.has_level = left.abs_diff(right) == 1;
        if !level.has_level {
            level.status = LevelStatus::Contradiction;
            continue;
        }

        let at_index_level = level.level.rem_euclid(interval) == 0;
        if chain.role == SymbolRole::IndexContour {
            solution.index_chains += 1;
            if !at_index_level {
                level.index_violation = true;
                solution.index_violations += 1;
            }
        } else if at_index_level && interval > 1 {
            solution.normal_at_index_level += 1;
        }
    }

    for tick in &mut solution.ticks {
        let Ok(index) = usize::try_from(tick.chain_index) else { continue };
        if !solution.chains[index].has_level {
            continue;
        }
        let (left, right) = faces_of(&solution.network.chains[index]);
        let (left, right) = (solution.face_level[left], solution.face_level[right]);
        tick.agrees = if tick.points_left { left < right } else { right < left };
    }
}

/// Gives each form line the level of the face it lies in, plus one half (`LevelFormLines`).
fn level_form_lines(solution: &mut LevelSolution, layers: &ExtractedLayers) {
    for line in layers.contours.iter().filter(|line| line.role == SymbolRole::FormLine) {
        // The votes keep the order in which the faces were first seen, as the C# `Dictionary` does, so
        // that among faces with the same count the first one seen wins.
        let mut votes: Vec<(i32, i32)> = Vec::new();
        let step = (line.points.len() / 15).max(1);
        for point in line.points.iter().step_by(step) {
            let face = solution.network.face_at(f64::from(point[0]), f64::from(point[1]));
            if face < 0 {
                continue;
            }
            match votes.iter_mut().find(|(candidate, _)| *candidate == face) {
                Some((_, count)) => *count += 1,
                None => votes.push((face, 1)),
            }
        }

        let (mut best_face, mut best_votes) = (-1, 0);
        for &(face, count) in &votes {
            if count > best_votes {
                best_votes = count;
                best_face = face;
            }
        }

        let face_level = usize::try_from(best_face).ok().map_or(NO_LEVEL, |face| solution.face_level[face]);
        let has_level = face_level != NO_LEVEL;
        solution.form_lines.push(FormLineLevel {
            line: line.clone(),
            has_level,
            level: if has_level { f64::from(face_level) + 0.5 } else { 0.0 },
            face: best_face,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::RectF;

    /// Builds a line of the contour layer.
    fn line(id: i32, role: SymbolRole, closed: bool, points: &[[f32; 2]]) -> TerrainLine {
        TerrainLine {
            id,
            symbol_id: "101.0".to_string(),
            role,
            closed,
            points: points.to_vec(),
            vertex_count: points.len(),
            length_mm: 0.0,
        }
    }

    /// Builds a slope tick at a location, drawn along a direction.
    fn tick(id: i32, location: [f32; 2], direction: (f64, f64)) -> TerrainPoint {
        TerrainPoint {
            id,
            symbol_id: "104.0".to_string(),
            role: SymbolRole::SlopeTick,
            location,
            rotation_degrees: 0.0,
            from_line: false,
            text: None,
            direction_x: direction.0,
            direction_y: direction.1,
        }
    }

    /// The distance to a segment clamps to its ends and accepts a segment of zero length.
    #[test]
    fn distance_to_segment_cases() {
        assert_eq!(distance_to_segment(5.0, 3.0, 0.0, 0.0, 10.0, 0.0), 3.0);
        assert_eq!(distance_to_segment(-3.0, 4.0, 0.0, 0.0, 10.0, 0.0), 5.0);
        assert_eq!(distance_to_segment(13.0, 4.0, 0.0, 0.0, 10.0, 0.0), 5.0);
        assert_eq!(distance_to_segment(3.0, 4.0, 0.0, 0.0, 0.0, 0.0), 5.0);
    }

    /// The residue of a negative level is positive, as in the C# expression.
    #[test]
    fn residue_of_negative_levels() {
        assert_eq!(residue_of(-1, 5), 4);
        assert_eq!(residue_of(-5, 5), 0);
        assert_eq!(residue_of(7, 5), 2);
    }

    /// An index contour across the map with a tick below it, a hill above it with an interrupted stub
    /// inside, and a form line: the tick side is lower, the index contour is brought to level 0, the hill
    /// is one level up, the stub has no level and the form line gets a half level.
    #[test]
    fn small_map() {
        let layers = ExtractedLayers {
            map_bounds: RectF { x: 0.0, y: 0.0, width: 100.0, height: 100.0 },
            unusable: 0,
            contours: vec![
                line(1, SymbolRole::IndexContour, false, &[[0.0, 50.0], [100.0, 50.0]]),
                line(2, SymbolRole::Contour, true, &[[40.0, 70.0], [60.0, 70.0], [50.0, 85.0]]),
                line(3, SymbolRole::FormLine, false, &[[10.0, 60.0], [30.0, 60.0]]),
                line(4, SymbolRole::Contour, false, &[[48.0, 74.0], [52.0, 74.0]]),
            ],
            ticks: vec![tick(1, [50.0, 49.9], (0.0, -1.0)), tick(2, [20.0, 59.9], (0.0, -1.0))],
            anchors: Vec::new(),
            inventory_lines: Vec::new(),
            inventory_points: Vec::new(),
            excluded: Vec::new(),
        };
        let solution = solve(&layers, &LevelOptions::default());

        assert_eq!(solution.chains.len(), 3);
        let across = &solution.chains[0];
        assert_eq!((across.ticks_left, across.ticks_right, across.low_side), (0, 1, -1));
        assert_eq!((across.evidence.as_str(), across.status, across.has_level), ("ticks", LevelStatus::Resolved, true));
        assert_eq!((across.level, across.index_violation), (0, false));
        let hill = &solution.chains[1];
        assert_eq!((hill.evidence.as_str(), hill.has_level, hill.level), ("closed", true, 1));
        let stub = &solution.chains[2];
        assert_eq!((stub.status, stub.has_level, stub.component), (LevelStatus::Interrupted, false, -1));

        assert_eq!(solution.component_chain_counts, vec![2]);
        assert_eq!((solution.index_chains, solution.index_violations, solution.tick_conflicts), (1, 0, 0));
        let level_at =
            |x: f64, y: f64| usize::try_from(solution.network.face_at(x, y)).ok().map(|face| solution.face_level[face]);
        assert_eq!(level_at(50.0, 10.0), Some(-1));
        assert_eq!(level_at(50.0, 60.0), Some(0));
        assert_eq!(level_at(50.0, 80.0), Some(1));

        assert_eq!(solution.ticks.len(), 2);
        let first = &solution.ticks[0];
        assert_eq!((first.chain_index, first.points_left, first.agrees), (0, false, true));
        assert_eq!((solution.ticks[1].chain_index, solution.ticks[1].on_form_line), (-1, true));
        assert_eq!(solution.form_lines.len(), 1);
        let form = &solution.form_lines[0];
        assert_eq!((form.line.id, form.has_level, form.level), (3, true, 0.5));
        assert_eq!(form.face, solution.network.face_at(50.0, 60.0));
    }

    /// Prints the time of `solve` on the sample map of the reference data (run with `--ignored`).
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn sample_map_timing() -> Result<(), crate::Error> {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/out/sample/terrain/layers.json");
        let layers = ExtractedLayers::load(&path)?;
        let start = std::time::Instant::now();
        let solution = solve(&layers, &LevelOptions::default());
        println!("solve: {:?} for {} chains", start.elapsed(), solution.chains.len());
        Ok(())
    }
}
