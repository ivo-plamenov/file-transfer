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
