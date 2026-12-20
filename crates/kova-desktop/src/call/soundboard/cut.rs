use std::ops::Range;

use kova_core::MAX_SOUND_SECONDS;

const SHORTEST_MS: u64 = 200;
const WINDOW_MS: u64 = 30_000;
const LONGEST_MS: u64 = MAX_SOUND_SECONDS as u64 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub start_ms: u64,
    pub end_ms: u64,
    window_ms: u64,
    length_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Start,
    End,
    Part { offset_ms: u64 },
}

impl Cut {
    pub fn new(length_ms: u64) -> Self {
        Self {
            start_ms: 0,
            end_ms: length_ms.min(LONGEST_MS),
            window_ms: 0,
            length_ms,
        }
    }

    pub fn duration_ms(self) -> u64 {
        self.end_ms - self.start_ms
    }

    pub fn is_zoomed(self) -> bool {
        self.length_ms > WINDOW_MS
    }

    pub fn window(self) -> (u64, u64) {
        (
            self.window_ms,
            self.window_ms + self.length_ms.min(WINDOW_MS),
        )
    }

    pub fn peaks(self, count: usize) -> Range<usize> {
        let (from, to) = self.window();
        let place = |at_ms: u64| (self.share(at_ms) * count as f32).round() as usize;
        place(from).min(count)..place(to).min(count)
    }

    pub fn at(self, fraction: f32) -> u64 {
        let (from, to) = self.window();
        from + (f64::from(fraction) * (to - from) as f64).round() as u64
    }

    pub fn fraction(self, at_ms: u64) -> f32 {
        let (from, to) = self.window();
        at_ms.saturating_sub(from) as f32 / (to - from).max(1) as f32
    }

    pub fn share(self, at_ms: u64) -> f32 {
        at_ms as f32 / self.length_ms.max(1) as f32
    }

    pub fn show(&mut self, fraction: f32) {
        let middle = (f64::from(fraction) * self.length_ms as f64) as u64;
        let last = self.length_ms.saturating_sub(WINDOW_MS);
        let (inset, duration) = (self.start_ms - self.window_ms, self.duration_ms());
        self.window_ms = middle.saturating_sub(WINDOW_MS / 2).min(last);
        self.start_ms = self.window_ms + inset;
        self.end_ms = self.start_ms + duration;
    }

    pub fn grip(self, at_ms: u64, reach_ms: u64) -> Grip {
        let (to_start, to_end) = (at_ms.abs_diff(self.start_ms), at_ms.abs_diff(self.end_ms));
        let inside = (self.start_ms..=self.end_ms).contains(&at_ms);
        if inside && to_start.min(to_end) > reach_ms {
            Grip::Part {
                offset_ms: at_ms - self.start_ms,
            }
        } else if to_start <= to_end {
            Grip::Start
        } else {
            Grip::End
        }
    }

    pub fn drag(&mut self, grip: Grip, at_ms: u64) {
        let (from, to) = self.window();
        match grip {
            Grip::Start => {
                let earliest = self.end_ms.saturating_sub(LONGEST_MS).max(from);
                let latest = self.end_ms.saturating_sub(SHORTEST_MS).max(earliest);
                self.start_ms = at_ms.clamp(earliest, latest);
            }
            Grip::End => {
                let latest = to.min(self.start_ms + LONGEST_MS);
                let earliest = (self.start_ms + SHORTEST_MS).min(latest);
                self.end_ms = at_ms.clamp(earliest, latest);
            }
            Grip::Part { offset_ms } => {
                let duration = self.duration_ms();
                let start = at_ms.saturating_sub(offset_ms);
                self.start_ms = start.clamp(from, to - duration);
                self.end_ms = self.start_ms + duration;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_file_starts_with_the_longest_part_that_fits() {
        assert_eq!(Cut::new(60_000).duration_ms(), LONGEST_MS);
        assert_eq!(Cut::new(3_000).duration_ms(), 3_000);
    }

    #[test]
    fn the_handles_keep_the_part_between_the_shortest_and_the_longest() {
        let mut cut = Cut::new(60_000);
        cut.drag(Grip::Start, 14_950);
        assert_eq!(cut.duration_ms(), SHORTEST_MS);
        cut.drag(Grip::End, 60_000);
        assert_eq!(cut.duration_ms(), LONGEST_MS);
        cut.drag(Grip::Start, 0);
        assert_eq!(cut.duration_ms(), LONGEST_MS);
        let mut short = Cut::new(100);
        short.drag(Grip::Start, 90);
        short.drag(Grip::End, 0);
        assert_eq!((short.start_ms, short.end_ms), (0, 100));
    }

    #[test]
    fn moving_the_part_keeps_its_length_and_stays_in_the_file() {
        let mut cut = Cut::new(20_000);
        cut.drag(Grip::End, 5_000);
        let grip = cut.grip(2_000, 100);
        assert_eq!(grip, Grip::Part { offset_ms: 2_000 });
        cut.drag(grip, 50_000);
        assert_eq!((cut.start_ms, cut.end_ms), (15_000, 20_000));
        cut.drag(grip, 0);
        assert_eq!((cut.start_ms, cut.end_ms), (0, 5_000));
    }

    #[test]
    fn a_press_outside_takes_the_nearer_handle() {
        let mut cut = Cut::new(20_000);
        cut.drag(Grip::End, 9_000);
        cut.drag(Grip::Start, 5_000);
        assert_eq!(cut.grip(1_000, 100), Grip::Start);
        assert_eq!(cut.grip(15_000, 100), Grip::End);
        assert_eq!(cut.grip(8_950, 100), Grip::End);
    }

    #[test]
    fn the_chosen_part_moves_along_with_the_window() {
        let mut cut = Cut::new(180_000);
        assert!(cut.is_zoomed() && !Cut::new(30_000).is_zoomed());
        cut.drag(Grip::End, 4_000);
        cut.drag(Grip::Start, 1_000);
        cut.show(0.5);
        assert_eq!(cut.window(), (75_000, 105_000));
        assert_eq!((cut.start_ms, cut.end_ms), (76_000, 79_000));
        assert_eq!(cut.at(1.0), 105_000);
        cut.show(1.0);
        assert_eq!(cut.window(), (150_000, 180_000));
        cut.drag(Grip::Start, 0);
        assert_eq!(cut.start_ms, 150_000);
    }
}
