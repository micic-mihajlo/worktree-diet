//! The hero's pixel meter and the "ready to reclaim" number, as values over time. The view only draws them.
//!
//! Cells flip one at a time rather than fading, so the motion stays pixel-true, and the number counts along
//! with them. The scale holds the largest total seen this session, so space you free shows up as freed cells.

use crate::format::Scale;
use crate::model::apportion;
use crate::report::State;

/// The first report sweeps in from the left; later ones move the boundaries between layers.
const SWEEP_MS: f64 = 1100.0;
/// The row bars grow alongside the sweep, a row at a time, and finish a little after it.
const INTRO_MS: f64 = 1250.0;
const CHANGE_MS: f64 = 700.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    In(State),
    Freed,
}

pub const LAYERS: [Layer; 4] =
    [Layer::In(State::LikelyInactive), Layer::In(State::Review), Layer::In(State::Recent), Layer::Freed];

impl Layer {
    pub fn word(self) -> &'static str {
        match self {
            Layer::In(State::LikelyInactive) => "ready",
            Layer::In(State::Review) => "review",
            Layer::In(State::Recent) => "recent",
            Layer::Freed => "freed",
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Motion {
    Still,
    Intro { started: Option<f64>, elapsed: f64 },
    Change { from: [u64; 4], started: Option<f64>, elapsed: f64 },
}

pub struct Meter {
    scale: u64,
    /// Bytes per layer, in `LAYERS` order.
    bytes: Option<[u64; 4]>,
    motion: Motion,
}

impl Default for Meter {
    fn default() -> Self {
        Self { scale: 0, bytes: None, motion: Motion::Still }
    }
}

/// How many cells each layer has, and where along the meter it ends.
fn ends(bytes: [u64; 4], columns: usize) -> [usize; 4] {
    let mut end = 0;
    apportion(bytes, columns).map(|cells| {
        end += cells;
        end
    })
}

impl Meter {
    /// Moves to new totals, in `STATES` order. `animate` is off when the user prefers reduced motion.
    pub fn update(&mut self, [ready, review, recent]: [u64; 3], animate: bool) {
        let generated = ready + review + recent;
        self.scale = self.scale.max(generated);
        let next = [ready, review, recent, self.scale - generated];
        let previous = self.bytes.replace(next);
        self.motion = match previous {
            _ if !animate => Motion::Still,
            None => Motion::Intro { started: None, elapsed: 0.0 },
            Some(from) if from != next => Motion::Change { from, started: None, elapsed: 0.0 },
            Some(_) => Motion::Still,
        };
    }

    /// Advances to `now` (seconds). Returns whether there was anything to move, so frames stop at rest.
    pub fn tick(&mut self, now: f64) -> bool {
        let (started, elapsed, length) = match &mut self.motion {
            Motion::Still => return false,
            Motion::Intro { started, elapsed } => (started, elapsed, INTRO_MS),
            Motion::Change { started, elapsed, .. } => (started, elapsed, CHANGE_MS),
        };
        *elapsed = (now - *started.get_or_insert(now)) * 1000.0;
        if *elapsed >= length {
            self.motion = Motion::Still;
        }
        true
    }

    pub fn moving(&self) -> bool {
        !matches!(self.motion, Motion::Still)
    }

    /// Milliseconds into the first reveal, while it runs.
    pub fn intro(&self) -> Option<f64> {
        if let Motion::Intro { elapsed, .. } = self.motion { Some(elapsed) } else { None }
    }

    /// The layer each column shows, left to right; `None` is an empty cell.
    pub fn columns(&self, columns: usize) -> Vec<Option<Layer>> {
        let Some(bytes) = self.bytes else { return vec![None; columns] };
        let mut ends = ends(bytes, columns);
        let mut lit = columns;
        match self.motion {
            Motion::Still => {}
            Motion::Intro { elapsed, .. } => lit = (columns as f64 * elapsed / SWEEP_MS) as usize,
            Motion::Change { from, elapsed, .. } => {
                let before = self::ends(from, columns);
                let progress = (elapsed / CHANGE_MS).min(1.0);
                for (end, before) in ends.iter_mut().zip(before) {
                    *end = (before as f64 + (*end as f64 - before as f64) * progress).round() as usize;
                }
            }
        }
        (0..columns)
            .map(|column| {
                let layer = ends.iter().position(|&end| column < end);
                layer.filter(|_| column < lit).map(|layer| LAYERS[layer])
            })
            .collect()
    }

    /// The legend under the meter: each layer with something in it, its size, and how many cells it spans.
    /// It changes once the cells have settled, so it never runs ahead of them; at first, each entry appears
    /// (`shown`) as the sweep reaches its cells.
    pub fn legend(&self, columns: usize) -> Vec<Entry> {
        let Some(latest) = self.bytes else { return Vec::new() };
        let bytes = if let Motion::Change { from, .. } = self.motion { from } else { latest };
        let cells = apportion(bytes, columns);
        let lit = self.intro().map_or(f64::MAX, |elapsed| columns as f64 * elapsed / SWEEP_MS);
        let mut start = 0;
        let mut entries = Vec::new();
        for (index, layer) in LAYERS.into_iter().enumerate() {
            if bytes[index] > 0 {
                entries.push(Entry { layer, bytes: bytes[index], cells: cells[index], shown: start as f64 <= lit });
            }
            start += cells[index];
        }
        entries
    }

    /// The headline number and its unit, plus the widest text it passes through while counting. It counts in
    /// the larger value's unit, so the unit never flickers.
    pub fn ready(&self) -> Option<Ready> {
        let [ready, ..] = self.bytes?;
        let (from, progress) = match self.motion {
            Motion::Still => (ready, 1.0),
            Motion::Intro { elapsed, .. } => (0, elapsed / SWEEP_MS),
            Motion::Change { from: [from, ..], elapsed, .. } => (from, elapsed / CHANGE_MS),
        };
        if progress >= 1.0 || from == ready {
            let scale = Scale::of(ready);
            return Some(Ready { value: scale.trimmed(ready), unit: scale.unit, widest: None });
        }
        let largest = from.max(ready);
        let scale = Scale::of(largest);
        let now = from as f64 + (ready as f64 - from as f64) * progress;
        Some(Ready { value: scale.fixed(now as u64), unit: scale.unit, widest: Some(scale.fixed(largest)) })
    }

    /// The meter in words: "4.2 GB ready, 1.1 GB review".
    pub fn describe(&self) -> String {
        let bytes = self.bytes.unwrap_or_default();
        let parts: Vec<String> = LAYERS
            .iter()
            .zip(bytes)
            .filter(|(_, bytes)| *bytes > 0)
            .map(|(layer, bytes)| format!("{} {}", crate::format::bytes(bytes), layer.word()))
            .collect();
        if parts.is_empty() { "Nothing generated".to_owned() } else { parts.join(", ") }
    }
}

pub struct Entry {
    pub layer: Layer,
    pub bytes: u64,
    pub cells: usize,
    pub shown: bool,
}

pub struct Ready {
    pub value: String,
    pub unit: &'static str,
    pub widest: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: Option<Layer> = Some(LAYERS[0]);
    const REVIEW: Option<Layer> = Some(LAYERS[1]);
    const FREED: Option<Layer> = Some(Layer::Freed);
    const GB: u64 = 1 << 30;

    fn count(cells: &[Option<Layer>], layer: Option<Layer>) -> usize {
        cells.iter().filter(|&&cell| cell == layer).count()
    }

    #[test]
    fn the_first_report_sweeps_in_and_counts_up() {
        let mut meter = Meter::default();
        assert_eq!(meter.columns(10), [None; 10]);
        meter.update([6 * GB, 4 * GB, 0], true);
        assert!(meter.tick(0.0));
        assert_eq!(count(&meter.columns(10), None), 10);
        assert_eq!(meter.ready().unwrap().value, "0.00");
        meter.tick(0.55);
        assert_eq!(count(&meter.columns(10), None), 5);
        assert_eq!(meter.ready().unwrap().value, "3.00");
        meter.tick(1.3);
        assert_eq!(meter.columns(10), [[READY; 6].as_slice(), &[REVIEW; 4]].concat());
        assert_eq!(meter.ready().unwrap().value, "6");
        assert!(!meter.tick(1.4), "nothing left to move");
    }

    #[test]
    fn freed_space_keeps_the_scale_and_moves_cell_by_cell() {
        let mut meter = Meter::default();
        meter.update([6 * GB, 4 * GB, 0], false);
        meter.update([0, 4 * GB, 0], true);
        meter.tick(1.0);
        assert_eq!(count(&meter.columns(10), READY), 6, "starts where it was");
        assert_eq!(meter.legend(10).len(), 2, "the legend waits for the cells");
        meter.tick(1.35);
        assert_eq!(count(&meter.columns(10), READY), 3);
        meter.tick(2.0);
        assert_eq!(meter.columns(10), [[REVIEW; 4].as_slice(), &[FREED; 6]].concat());
        assert_eq!(meter.describe(), "4 GB review, 6 GB freed");
    }

    #[test]
    fn reduced_motion_and_unchanged_reports_do_not_move() {
        let mut meter = Meter::default();
        meter.update([GB, 0, 0], false);
        assert!(!meter.moving());
        meter.update([GB, 0, 0], true);
        assert!(!meter.moving());
    }
}
