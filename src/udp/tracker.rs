#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    New,
    Duplicate,
    Invalid,
}

pub struct ArrivalTracker {
    seen: Vec<bool>, // index = seq - 1
    highest: u32,
    pub unique: u32,
    pub duplicates: u32,
    pub out_of_order: u32,
    pub max_distance: u32,
}

impl ArrivalTracker {
    pub fn new(total_chunks: usize) -> Self {
        ArrivalTracker {
            seen: vec![false; total_chunks],
            highest: 0,
            unique: 0,
            duplicates: 0,
            out_of_order: 0,
            max_distance: 0,
        }
    }

    pub fn record(&mut self, seq: u32) -> Arrival {
        let idx = match seq.checked_sub(1) {
            Some(i) if (i as usize) < self.seen.len() => i as usize,
            _ => return Arrival::Invalid,
        };

        if self.seen[idx] {
            self.duplicates += 1;
            return Arrival::Duplicate;
        }

        self.seen[idx] = true;
        self.unique += 1;

        if seq < self.highest {
            self.out_of_order += 1;
            self.max_distance = self.max_distance.max(self.highest - seq);
        } else {
            self.highest = seq;
        }
        Arrival::New
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracker_measures_reordering() {
        let mut t = ArrivalTracker::new(5);
        for seq in [1, 2, 4, 3, 5] {
            t.record(seq);
        }
        assert_eq!((t.unique, t.out_of_order, t.max_distance), (5, 1, 1));

        let mut t = ArrivalTracker::new(5);
        for seq in [1, 5, 2, 2] {
            t.record(seq);
        }
        assert_eq!((t.unique, t.duplicates, t.out_of_order, t.max_distance), (3, 1, 1, 3));
    }

    #[test]
    fn tracker_rejects_out_of_range() {
        let mut t = ArrivalTracker::new(3);
        assert_eq!(t.record(0), Arrival::Invalid);
        assert_eq!(t.record(4), Arrival::Invalid);
        assert_eq!(t.record(3), Arrival::New);
        assert_eq!(t.record(3), Arrival::Duplicate);
    }
}
