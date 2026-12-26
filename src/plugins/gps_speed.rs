use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::geo_data::valid_position;
use crate::gps::{bearing_deg, distance_nm};

const FAST_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
const FAST_SAMPLE_COUNT: usize = 11;
const SLOW_SAMPLE_INTERVAL: Duration = Duration::from_secs(2);
const SLOW_SAMPLE_COUNT: usize = 31;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CogMode {
    Direct,
    Fast,
    Slow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Speed in knots.
    pub speed_knots: f64,
    /// Direction in degrees clockwise from true north.
    pub direction_deg: f64,
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    position: (f64, f64),
    at: Instant,
}

#[derive(Debug)]
pub struct PositionSpeed {
    samples: VecDeque<Sample>,
    last_sample_at: Option<Instant>,
    motion: Option<Motion>,
    sample_interval: Duration,
    sample_count: usize,
}

impl Default for PositionSpeed {
    fn default() -> Self {
        Self::new(SLOW_SAMPLE_INTERVAL, SLOW_SAMPLE_COUNT)
    }
}

impl PositionSpeed {
    pub fn fast() -> Self {
        Self::new(FAST_SAMPLE_INTERVAL, FAST_SAMPLE_COUNT)
    }

    pub fn slow() -> Self {
        Self::new(SLOW_SAMPLE_INTERVAL, SLOW_SAMPLE_COUNT)
    }

    pub fn new(sample_interval: Duration, sample_count: usize) -> Self {
        assert!(sample_count > 0, "sample_count must be greater than zero");
        Self {
            samples: VecDeque::with_capacity(sample_count),
            last_sample_at: None,
            motion: None,
            sample_interval,
            sample_count,
        }
    }

    #[cfg(test)]
    pub fn sample_interval(&self) -> Duration {
        self.sample_interval
    }

    #[cfg(test)]
    pub fn sample_count(&self) -> usize {
        self.sample_count
    }

    /// Records a position at most once per configured sample interval.
    ///
    /// Until the memory is full, this returns `None`. Afterwards it returns
    /// the motion between the oldest and newest retained positions.
    pub fn update(&mut self, position: (f64, f64), now: Instant) -> Option<Motion> {
        if !valid_position(position) {
            return self.motion;
        }
        if self
            .last_sample_at
            .is_some_and(|at| now.saturating_duration_since(at) < self.sample_interval)
        {
            return self.motion;
        }
        self.last_sample_at = Some(now);
        self.samples.push_back(Sample { position, at: now });
        if self.samples.len() > self.sample_count {
            self.samples.pop_front();
        }
        if self.samples.len() < self.sample_count {
            return self.motion;
        }

        let first = self.samples.front()?;
        let last = self.samples.back()?;
        let elapsed = last.at.saturating_duration_since(first.at).as_secs_f64();
        if elapsed <= 0.0 {
            return self.motion;
        }
        let speed_knots = distance_nm(first.position, last.position) * 3600.0 / elapsed;
        self.motion = Some(Motion {
            speed_knots,
            direction_deg: bearing_deg(first.position, last.position),
        });
        self.motion
    }

    pub fn reset(&mut self) {
        self.samples.clear();
        self.last_sample_at = None;
        self.motion = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PositionSpeed, FAST_SAMPLE_COUNT, FAST_SAMPLE_INTERVAL, SLOW_SAMPLE_COUNT,
        SLOW_SAMPLE_INTERVAL,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn slow_window_uses_thirty_one_positions_for_sixty_seconds() {
        let start = Instant::now();
        let mut speed = PositionSpeed::default();
        let mut motion = None;
        for index in 0..SLOW_SAMPLE_COUNT {
            motion = speed.update(
                (0.0, index as f64 * (1.0 / 60.0) / 30.0),
                start + SLOW_SAMPLE_INTERVAL * index as u32,
            );
            if index + 1 < SLOW_SAMPLE_COUNT {
                assert_eq!(motion, None);
            }
        }
        let motion = motion.expect("the sixty-second window is full");
        assert!((motion.speed_knots - 60.0).abs() < 0.1);
    }

    #[test]
    fn calculates_northward_speed_in_knots() {
        let start = Instant::now();
        let mut speed = PositionSpeed::default();
        for index in 0..SLOW_SAMPLE_COUNT {
            let latitude = index as f64 * (1.0 / 60.0) / 30.0;
            speed.update((0.0, latitude), start + SLOW_SAMPLE_INTERVAL * index as u32);
        }
        let motion = speed.update(
            (0.0, 30.0 / 60.0 / 30.0),
            start + SLOW_SAMPLE_INTERVAL * 30 + Duration::from_millis(1),
        );
        let motion = motion.expect("the rolling memory is full");
        assert!((motion.speed_knots - 60.0).abs() < 0.1);
        assert_eq!(motion.direction_deg, 0.0);
    }

    #[test]
    fn invalid_positions_reset_only_when_requested() {
        let mut speed = PositionSpeed::default();
        assert_eq!(speed.update((181.0, 0.0), Instant::now()), None);
        speed.reset();
        assert_eq!(speed.update((0.0, 0.0), Instant::now()), None);
    }

    #[test]
    fn accepts_instance_specific_sampling_parameters() {
        let speed = PositionSpeed::new(Duration::from_secs(1), 10);
        assert_eq!(speed.sample_interval(), Duration::from_secs(1));
        assert_eq!(speed.sample_count(), 10);
    }

    #[test]
    fn fast_window_uses_eleven_positions_for_ten_seconds() {
        let start = Instant::now();
        let mut speed = PositionSpeed::new(FAST_SAMPLE_INTERVAL, FAST_SAMPLE_COUNT);
        let mut motion = None;
        for index in 0..FAST_SAMPLE_COUNT {
            motion = speed.update(
                (0.0, index as f64 * (1.0 / 60.0) / 60.0),
                start + FAST_SAMPLE_INTERVAL * index as u32,
            );
            if index + 1 < FAST_SAMPLE_COUNT {
                assert_eq!(motion, None);
            }
        }
        let motion = motion.expect("the ten-second window is full");
        assert!((motion.speed_knots - 60.0).abs() < 0.1);
    }
}
