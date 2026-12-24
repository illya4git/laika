//! Splits a live audio stream into phrases using voice activity detection.

use std::collections::VecDeque;

use crate::stt::SAMPLE_RATE;

/// The detector works on 16 ms frames.
const FRAME: usize = 256;

const fn frames(ms: usize) -> usize {
    ms * SAMPLE_RATE as usize / 1000 / FRAME
}

/// Audio kept from before speech was detected, so the first sound isn't clipped.
const PRE_ROLL: usize = frames(320);
/// This much silence ends a phrase.
const END_SILENCE: usize = frames(600);
/// Silence left at the end of a finished phrase.
const TAIL: usize = frames(240);
/// Anything with less speech is a click or cough. Whisper invents text for near-silence.
const MIN_VOICE: usize = frames(160);
/// Long phrases are split, because every refresh re-sends the whole phrase.
const MAX_PHRASE: usize = frames(15_000);
/// How far back to look for a quiet place to split a long phrase.
const SPLIT_WINDOW: usize = frames(3_000);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase {
    /// Position of the first sample in the stream.
    pub start: u64,
    pub samples: Vec<i16>,
}

impl Phrase {
    pub fn end(&self) -> u64 {
        self.start + self.samples.len() as u64
    }
}

struct Open {
    phrase: Phrase,
    /// Whether each frame contained speech.
    voiced: Vec<bool>,
}

impl Open {
    fn voice_frames(&self) -> usize {
        self.voiced.iter().filter(|v| **v).count()
    }

    fn trailing_silence(&self) -> usize {
        self.voiced.iter().rev().take_while(|v| !**v).count()
    }
}

/// Tells whether a frame contains speech.
type Detect = Box<dyn FnMut(&[i16]) -> bool + Send>;

pub struct PhraseSplitter {
    detect: Detect,
    /// Samples that don't fill a frame yet.
    partial: Vec<i16>,
    pre_roll: VecDeque<i16>,
    open: Option<Open>,
    /// Samples processed so far.
    position: u64,
}

impl Default for PhraseSplitter {
    fn default() -> Self {
        let mut detector = earshot::Detector::default();
        Self::new(Box::new(move |frame| detector.predict(frame).is_voice()))
    }
}

impl PhraseSplitter {
    pub fn new(detect: Detect) -> Self {
        Self {
            detect,
            partial: Vec::new(),
            pre_roll: VecDeque::new(),
            open: None,
            position: 0,
        }
    }

    /// Adds audio and returns the phrases that it completed.
    pub fn push(&mut self, samples: &[i16]) -> Vec<Phrase> {
        self.partial.extend_from_slice(samples);
        let buffered = std::mem::take(&mut self.partial);
        let (whole, rest) = buffered.as_chunks::<FRAME>();
        let mut done = Vec::new();
        for frame in whole {
            let voiced = (self.detect)(frame);
            done.extend(self.push_frame(frame, voiced));
        }
        self.partial = rest.to_vec();
        done
    }

    /// The phrase being spoken, once it has enough speech to be worth transcribing.
    pub fn current(&self) -> Option<&Phrase> {
        self.open
            .as_ref()
            .filter(|o| o.voice_frames() >= MIN_VOICE)
            .map(|o| &o.phrase)
    }

    /// Ends the stream, returning any unfinished phrase.
    pub fn finish(&mut self) -> Option<Phrase> {
        self.close()
    }

    fn push_frame(&mut self, frame: &[i16], voiced: bool) -> Option<Phrase> {
        self.position += FRAME as u64;
        let Some(open) = &mut self.open else {
            self.pre_roll.extend(frame);
            if voiced {
                let samples: Vec<i16> = self.pre_roll.drain(..).collect();
                let mut flags = vec![false; samples.len() / FRAME];
                *flags.last_mut()? = true;
                self.open = Some(Open {
                    phrase: Phrase {
                        start: self.position - samples.len() as u64,
                        samples,
                    },
                    voiced: flags,
                });
            } else if self.pre_roll.len() > PRE_ROLL * FRAME {
                self.pre_roll.drain(..FRAME);
            }
            return None;
        };

        open.phrase.samples.extend_from_slice(frame);
        open.voiced.push(voiced);
        if open.trailing_silence() >= END_SILENCE {
            self.close()
        } else if open.voiced.len() >= MAX_PHRASE {
            Some(self.split())
        } else {
            None
        }
    }

    fn close(&mut self) -> Option<Phrase> {
        let mut open = self.open.take()?;
        let extra = open.trailing_silence().saturating_sub(TAIL) * FRAME;
        let keep = open.phrase.samples.len() - extra;
        // The next phrase may start right away, so its pre-roll comes from this silence.
        let from = keep.max(open.phrase.samples.len().saturating_sub(PRE_ROLL * FRAME));
        self.pre_roll = open.phrase.samples[from..].iter().copied().collect();
        open.phrase.samples.truncate(keep);
        (open.voice_frames() >= MIN_VOICE).then_some(open.phrase)
    }

    /// Cuts a long phrase at its quietest recent frame and carries on with the rest.
    fn split(&mut self) -> Phrase {
        let open = self.open.as_mut().expect("split needs an open phrase");
        let count = open.voiced.len();
        let quietest = (count - SPLIT_WINDOW..count)
            .min_by_key(|&i| {
                open.phrase.samples[i * FRAME..(i + 1) * FRAME]
                    .iter()
                    .map(|&s| i64::from(s).pow(2))
                    .sum::<i64>()
            })
            .expect("the split window is never empty");
        let rest = open.phrase.samples.split_off(quietest * FRAME);
        let rest_voiced = open.voiced.split_off(quietest);
        let start = open.phrase.end();
        let first = std::mem::replace(
            &mut open.phrase,
            Phrase {
                start,
                samples: rest,
            },
        );
        open.voiced = rest_voiced;
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds `count` frames of a constant level.
    fn feed(s: &mut PhraseSplitter, count: usize, level: i16, voiced: bool) -> Vec<Phrase> {
        (0..count)
            .filter_map(|_| s.push_frame(&[level; FRAME], voiced))
            .collect()
    }

    #[test]
    fn ends_a_phrase_after_silence_and_keeps_its_edges() {
        let mut s = PhraseSplitter::default();
        assert!(feed(&mut s, 100, 0, false).is_empty());
        assert!(feed(&mut s, 50, 9, true).is_empty());
        let done = feed(&mut s, END_SILENCE, 0, false);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].samples.len(), (PRE_ROLL + 50 + TAIL) * FRAME);
        assert_eq!(done[0].start, ((100 - PRE_ROLL) * FRAME) as u64);
        assert!(s.current().is_none());
    }

    #[test]
    fn phrases_never_overlap() {
        let mut s = PhraseSplitter::default();
        let mut done = Vec::new();
        for _ in 0..3 {
            done.extend(feed(&mut s, 40, 9, true));
            done.extend(feed(&mut s, END_SILENCE, 0, false));
        }
        assert_eq!(done.len(), 3);
        assert!(done.windows(2).all(|w| w[0].end() <= w[1].start));
    }

    #[test]
    fn short_pauses_stay_inside_a_phrase() {
        let mut s = PhraseSplitter::default();
        feed(&mut s, 20, 9, true);
        assert!(feed(&mut s, END_SILENCE - 1, 0, false).is_empty());
        assert!(feed(&mut s, 20, 9, true).is_empty());
        assert!(s.finish().is_some());
    }

    #[test]
    fn ignores_clicks() {
        let mut s = PhraseSplitter::default();
        feed(&mut s, MIN_VOICE - 1, 9, true);
        assert!(s.current().is_none());
        assert!(feed(&mut s, END_SILENCE, 0, false).is_empty());
    }

    #[test]
    fn splits_long_speech_at_the_quietest_point_without_losing_audio() {
        let mut s = PhraseSplitter::default();
        let before = MAX_PHRASE - 50;
        assert!(feed(&mut s, before, 900, true).is_empty());
        feed(&mut s, 1, 5, true);
        let done = feed(&mut s, 49, 900, true);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].samples.len(), before * FRAME);
        let rest = s.finish().unwrap();
        assert_eq!(rest.start, done[0].end());
        assert_eq!(rest.samples.len(), 50 * FRAME);
        assert_eq!(rest.samples[0], 5);
    }

    #[test]
    fn silence_and_odd_chunk_sizes_produce_nothing() {
        let mut s = PhraseSplitter::default();
        for _ in 0..500 {
            assert!(s.push(&[0; 333]).is_empty());
        }
        assert!(s.finish().is_none());
        assert_eq!(s.position, (500 * 333 / FRAME * FRAME) as u64);
    }
}
