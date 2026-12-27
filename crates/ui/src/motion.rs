use std::time::Instant;

#[derive(Default)]
pub(crate) struct Motion {
    pub value: f32,
    pub target: f32,
    from: f32,
    seconds: f32,
    started: Option<Instant>,
}

impl Motion {
    pub fn active(&self) -> bool {
        self.started.is_some()
    }

    pub fn at(value: f32) -> Self {
        Self {
            value,
            target: value,
            ..Self::default()
        }
    }

    pub fn to(&mut self, target: f32, now: Instant, seconds: f32) {
        if self.target != target {
            self.advance(now);
            self.from = self.value;
            self.target = target;
            self.seconds = seconds;
            self.started = Some(now);
        }
    }

    pub fn advance(&mut self, now: Instant) -> bool {
        let Some(start) = self.started else {
            return false;
        };
        let t = now.saturating_duration_since(start).as_secs_f32() / self.seconds;
        if t >= 1.0 || self.from == self.target {
            self.value = self.target;
            self.started = None;
            return false;
        }
        // A quick acceleration followed by a longer ease-out, at any frame rate.
        let eased = 1.0 - (1.0 - t).powi(3) * (1.0 + 3.0 * t);
        self.value = self.from + (self.target - self.from) * eased;
        true
    }
}
