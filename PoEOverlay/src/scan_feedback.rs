use crate::{game_window::ClientRect, overlay_marker::OverlayMarker};
use std::time::{Duration, Instant};

pub struct ScanFeedback {
    _marker: OverlayMarker,
    game: (usize, ClientRect),
    expires_at: Instant,
}

impl ScanFeedback {
    pub fn show(game: (usize, ClientRect), message: &str) -> Option<Self> {
        match OverlayMarker::stash_feedback(&game.1, message) {
            Ok(marker) => Some(Self {
                _marker: marker,
                game,
                expires_at: Instant::now() + Duration::from_secs(3),
            }),
            Err(error) => {
                eprintln!("Could not display scan feedback: {error}");
                None
            }
        }
    }

    pub fn is_current(&self, game: Option<&(usize, ClientRect)>) -> bool {
        feedback_is_current(&self.game, self.expires_at, game, Instant::now())
    }
}

fn feedback_is_current(
    original: &(usize, ClientRect),
    expires_at: Instant,
    game: Option<&(usize, ClientRect)>,
    now: Instant,
) -> bool {
    game == Some(original) && now < expires_at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_expires_when_the_game_moves_resizes_or_loses_focus() {
        let bounds = ClientRect { left: -2560, top: 0, right: 0, bottom: 1440 };
        let original = (42, bounds);
        let now = Instant::now();
        let deadline = now + Duration::from_secs(3);
        assert!(bounds.supports_price_scans());
        assert!(feedback_is_current(&original, deadline, Some(&original), now));
        assert!(!feedback_is_current(&original, deadline, Some(&original), deadline));
        assert!(!feedback_is_current(&original, deadline, None, now));
        assert!(!feedback_is_current(&original, deadline, Some(&(43, bounds)), now));
        let moved = ClientRect { left: 0, right: 2560, ..bounds };
        let resized = ClientRect { bottom: 1080, ..bounds };
        assert!(!resized.supports_price_scans());
        for changed in [moved, resized] {
            assert!(!feedback_is_current(&original, deadline, Some(&(42, changed)), now));
        }
    }
}
