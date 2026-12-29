//! Campaign frames are spent even when a search discards a trial.
use super::Limited;
use crate::{
    Result,
    game::Game,
    proof::{Inputs, Taken},
    protocol::Segment,
    search::SearchDriver,
};

impl<D> Limited<'_, D> {
    pub(super) fn charge(&mut self, cost: u64) -> Result<()> {
        if cost > self.remaining || self.remaining == 0 {
            self.remaining = 0;
            return Err("Campaign frame budget exhausted".into());
        }
        self.remaining -= cost;
        Ok(())
    }
}

impl<D: SearchDriver> SearchDriver for Limited<'_, D> {
    fn game(&self) -> Game {
        self.inner.game()
    }

    fn restore(&mut self, checkpoint: &str) -> Result<()> {
        if let Some(road) = self.road.as_mut() {
            road.interrupt();
        }
        self.inner.restore(checkpoint)
    }

    fn mark(&mut self) -> Result<()> {
        self.inner.mark()
    }

    fn rewind(&mut self) -> Result<()> {
        if let Some(road) = self.road.as_mut() {
            road.interrupt();
        }
        self.inner.rewind()
    }

    fn idle(&mut self, frames: u64) -> Result<()> {
        self.charge(frames)?;
        if let Some(road) = self.road.as_mut() {
            road.interrupt();
        }
        self.inner.idle(frames)
    }

    fn checkpoint(&mut self, label: &str) -> Result<String> {
        self.inner.checkpoint(label)
    }

    fn play(&mut self, segments: &[Segment]) -> Result<()> {
        self.charge(segments.iter().map(|s| u64::from(s.frames)).sum())?;
        if let Some(road) = self.road.as_mut() {
            road.interrupt();
        }
        self.inner.play(segments)
    }

    fn alive(&mut self) -> bool {
        self.inner.alive()
    }

    fn memory(&self) -> &[u8] {
        self.inner.memory()
    }

    fn recorded(&self) -> Option<Taken> {
        self.inner.recorded()
    }

    fn way_to(&self, checkpoint: &str) -> Option<Inputs> {
        self.inner.way_to(checkpoint)
    }

    fn note_match(&mut self) {
        self.inner.note_match();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{observation::Observation, routine::Driver, testkit::overworld};

    #[derive(Default)]
    struct Trial {
        frame: u64,
        mark: u64,
        reads: usize,
    }

    impl Driver for Trial {
        fn run(&mut self, segments: &[Segment]) -> Result<Observation> {
            self.reads += 1;
            self.play(segments)?;
            Ok(overworld(vec![], 0))
        }

        fn frames(&self) -> u64 {
            self.frame
        }
    }

    impl SearchDriver for Trial {
        fn game(&self) -> Game {
            Game::Yellow
        }
        fn checkpoint(&mut self, _: &str) -> Result<String> {
            Ok(self.frame.to_string())
        }
        fn restore(&mut self, checkpoint: &str) -> Result<()> {
            self.frame = checkpoint.parse()?;
            Ok(())
        }
        fn mark(&mut self) -> Result<()> {
            self.mark = self.frame;
            Ok(())
        }
        fn rewind(&mut self) -> Result<()> {
            self.frame = self.mark;
            Ok(())
        }
        fn idle(&mut self, frames: u64) -> Result<()> {
            self.frame += frames;
            Ok(())
        }
        fn play(&mut self, segments: &[Segment]) -> Result<()> {
            for segment in segments {
                self.frame += u64::from(segment.frames);
            }
            Ok(())
        }
    }

    const TAP: Segment = Segment { keys: 1, frames: 2 };

    #[test]
    fn discarded_trials_still_count_toward_the_shared_budget() {
        let mut driver = Limited {
            road: None,
            inner: &mut Trial::default(),
            remaining: 9,
        };
        let start = driver.checkpoint("start").unwrap();
        driver.run(&[TAP]).unwrap();
        driver.mark().unwrap();
        driver.play(&[TAP, TAP]).unwrap();
        assert_eq!(driver.frames(), 6);
        assert_eq!(driver.inner.reads, 1);
        driver.rewind().unwrap();
        assert_eq!(driver.frames(), 2);
        driver.idle(3).unwrap();
        assert_eq!(driver.frames(), 5);
        driver.restore(&start).unwrap();
        assert_eq!(driver.frames(), 0);
        assert!(driver.idle(1).is_err());
        assert_eq!(driver.frames(), 0);
    }

    #[test]
    fn refusing_play_or_idle_also_blocks_smaller_retries() {
        for refuse_idle in [true, false] {
            let mut driver = Limited {
                road: None,
                inner: &mut Trial::default(),
                remaining: 3,
            };
            if refuse_idle {
                assert!(driver.idle(4).is_err());
            } else {
                assert!(driver.play(&[TAP, TAP]).is_err());
            }
            assert!(driver.play(&[TAP]).is_err());
            assert!(driver.idle(1).is_err());
            assert!(driver.run(&[TAP]).is_err());
            assert_eq!(driver.frames(), 0);
            assert_eq!(driver.inner.reads, 0);
        }
    }
}
