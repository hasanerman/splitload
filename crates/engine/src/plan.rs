#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub start: u64,
    pub end: u64,
    pub pos: u64,
    pub owned: bool,
}

impl Slot {
    pub fn remaining(&self) -> u64 {
        self.end.saturating_sub(self.pos)
    }

    pub fn done(&self) -> bool {
        self.pos >= self.end
    }
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub slots: Vec<Slot>,
}

pub const UNKNOWN_END: u64 = u64::MAX;

impl Plan {
    pub fn split(size: u64, parts: usize) -> Self {
        let parts = parts.max(1) as u64;
        let chunk = size.div_ceil(parts).max(1);
        let slots = (0..parts)
            .map(|i| (i * chunk, ((i + 1) * chunk).min(size)))
            .filter(|(s, e)| s < e)
            .map(|(start, end)| Slot {
                start,
                end,
                pos: start,
                owned: false,
            })
            .collect();
        Self { slots }
    }

    pub fn streaming() -> Self {
        Self {
            slots: vec![Slot {
                start: 0,
                end: UNKNOWN_END,
                pos: 0,
                owned: false,
            }],
        }
    }

    pub fn from_triples(triples: &[[u64; 3]]) -> Self {
        let slots = triples
            .iter()
            .map(|&[start, end, pos]| Slot {
                start,
                end,
                pos: pos.clamp(start, end),
                owned: false,
            })
            .collect();
        Self { slots }
    }

    pub fn triples(&self) -> Vec<[u64; 3]> {
        self.slots
            .iter()
            .map(|s| [s.start, s.end, s.pos.min(s.end)])
            .collect()
    }

    pub fn done(&self) -> bool {
        self.slots.iter().all(Slot::done)
    }

    pub fn downloaded(&self) -> u64 {
        self.slots.iter().map(|s| s.pos.min(s.end) - s.start).sum()
    }

    pub fn claim(&mut self, min_steal: u64) -> Option<usize> {
        if let Some(i) = self.slots.iter().position(|s| !s.owned && !s.done()) {
            self.slots[i].owned = true;
            return Some(i);
        }
        self.steal(min_steal)
    }

    // en yavaşı degil en cok kalanı bol, yavas olan zaten kalanı en cok olandır genelde
    fn steal(&mut self, min_steal: u64) -> Option<usize> {
        let (idx, victim) = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.owned && s.end != UNKNOWN_END)
            .max_by_key(|(_, s)| s.remaining())?;
        let rem = victim.remaining();
        if rem < min_steal.saturating_mul(2) {
            return None;
        }
        let mid = victim.pos + rem / 2;
        let old_end = victim.end;
        self.slots[idx].end = mid;
        self.slots.push(Slot {
            start: mid,
            end: old_end,
            pos: mid,
            owned: true,
        });
        Some(self.slots.len() - 1)
    }

    pub fn release(&mut self, idx: usize) {
        if let Some(s) = self.slots.get_mut(idx) {
            s.owned = false;
        }
    }

    pub fn release_all(&mut self) {
        self.slots.iter_mut().for_each(|s| s.owned = false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_covers_whole_file() {
        let p = Plan::split(1003, 4);
        assert_eq!(p.slots.first().unwrap().start, 0);
        assert_eq!(p.slots.last().unwrap().end, 1003);
        for w in p.slots.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }
    }

    #[test]
    fn split_tiny_file() {
        let p = Plan::split(2, 8);
        assert_eq!(p.slots.len(), 2);
    }

    #[test]
    fn claim_then_steal() {
        let mut p = Plan::split(1000, 2);
        assert_eq!(p.claim(10), Some(0));
        assert_eq!(p.claim(10), Some(1));
        p.slots[1].pos = 1000;
        p.slots[0].pos = 100;
        let stolen = p.claim(10).unwrap();
        assert_eq!(p.slots[0].end, 300);
        assert_eq!(p.slots[stolen].start, 300);
        assert_eq!(p.slots[stolen].end, 500);
    }

    #[test]
    fn no_steal_when_small() {
        let mut p = Plan::split(100, 1);
        p.claim(64);
        assert_eq!(p.claim(64), None);
    }

    #[test]
    fn roundtrip_triples() {
        let mut p = Plan::split(500, 3);
        p.slots[1].pos += 7;
        let q = Plan::from_triples(&p.triples());
        assert_eq!(q.downloaded(), 7);
    }
}
