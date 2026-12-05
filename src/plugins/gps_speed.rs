use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::geo_data::valid_position;
use crate::gps::{bearing_deg, distance_nm};

const SAMPLE_INTERVAL: Duration = Duration::from_secs(2);
const SAMPLE_COUNT: usize = 30;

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
}

impl Default for PositionSpeed {
    fn default() -> Self {
        Self {
            samples: VecDeque::with_capacity(SAMPLE_COUNT),
            last_sample_at: None,
            motion: None,
        }
    }
}

impl PositionSpeed {
    /// Records a position at most once every two seconds.
    ///
    /// Until the memory is full, this returns `None`. Afterwards it returns
    /// the motion between the oldest and newest retained positions.
    pub fn update(&mut self, position: (f64, f64), now: Instant) -> Option<Motion> {
        if !valid_position(position) {
            return self.motion;
        }
        if self
            .last_sample_at
            .is_some_and(|at| now.saturating_duration_since(at) < SAMPLE_INTERVAL)
        {
            return self.motion;
        }
        self.last_sample_at = Some(now);
        self.samples.push_back(Sample { position, at: now });
        if self.samples.len() > SAMPLE_COUNT {
            self.samples.pop_front();
        }
        if self.samples.len() < SAMPLE_COUNT {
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
    use super::{PositionSpeed, SAMPLE_COUNT, SAMPLE_INTERVAL};
    use std::time::{Duration, Instant};

    #[test]
    fn samples_every_two_seconds_and_waits_for_thirty_positions() {
        let start = Instant::now();
        let mut speed = PositionSpeed::default();
        for index in 0..SAMPLE_COUNT {
            let result = speed.update(
                (0.0, index as f64 * 0.001),
                start + SAMPLE_INTERVAL * index as u32,
            );
            if index + 1 < SAMPLE_COUNT {
                assert_eq!(result, None);
            }
        }
        assert!(speed
            .update(
                (0.0, 0.029),
                start + SAMPLE_INTERVAL * 29 + Duration::from_millis(1)
            )
            .is_some());
    }

    #[test]
    fn calculates_northward_speed_in_knots() {
        let start = Instant::now();
        let mut speed = PositionSpeed::default();
        for index in 0..SAMPLE_COUNT {
            let latitude = index as f64 * (1.0 / 60.0) / 30.0;
            speed.update((0.0, latitude), start + SAMPLE_INTERVAL * index as u32);
        }
        let motion = speed.update(
            (0.0, 29.0 / 60.0 / 30.0),
            start + SAMPLE_INTERVAL * 29 + Duration::from_millis(1),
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
}
