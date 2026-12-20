use kova_core::Chime;

// What the user asked for and the call has not done yet. Other devices, a handoff or
// a new call also change the sound, and those changes stay silent.
#[derive(Default)]
pub(super) struct Asked {
    pub muted: Option<bool>,
    pub deafened: Option<bool>,
}

impl Asked {
    pub fn answer(&mut self, muted: bool, deafened: bool) -> Option<Chime> {
        let mute = self.muted.take_if(|asked| *asked == muted);
        let deafen = self.deafened.take_if(|asked| *asked == deafened);
        match (deafen, mute) {
            (Some(true), _) => Some(Chime::Deafen),
            (Some(false), _) => Some(Chime::Undeafen),
            (None, Some(true)) => Some(Chime::Mute),
            (None, Some(false)) => Some(Chime::Unmute),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn muted(asked: bool) -> Asked {
        Asked {
            muted: Some(asked),
            ..Asked::default()
        }
    }

    fn deafened(asked: bool) -> Asked {
        Asked {
            deafened: Some(asked),
            ..Asked::default()
        }
    }

    #[test]
    fn each_choice_sounds_once_whatever_the_other_one_is() {
        for other in [false, true] {
            for (on, mute, deafen) in [
                (true, Chime::Mute, Chime::Deafen),
                (false, Chime::Unmute, Chime::Undeafen),
            ] {
                let mut asked = muted(on);
                assert_eq!(asked.answer(!on, other), None);
                assert_eq!(asked.answer(on, other), Some(mute));
                assert_eq!(asked.answer(on, other), None);
                let mut asked = deafened(on);
                assert_eq!(asked.answer(other, !on), None);
                assert_eq!(asked.answer(other, on), Some(deafen));
                assert_eq!(asked.answer(other, on), None);
            }
        }
    }

    #[test]
    fn two_quick_choices_both_sound() {
        let mut asked = Asked {
            muted: Some(true),
            deafened: Some(true),
        };
        assert_eq!(asked.answer(true, false), Some(Chime::Mute));
        assert_eq!(asked.answer(true, true), Some(Chime::Deafen));
    }

    #[test]
    fn changes_nobody_asked_for_are_silent() {
        for (muted, deafened) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(Asked::default().answer(muted, deafened), None);
        }
    }
}
