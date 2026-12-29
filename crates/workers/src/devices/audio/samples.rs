//! Immutable 24 kHz mono samples. The offline baker handles EQ, trimming,
//! loudness matching and loop seams. The callback only interpolates PCM.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Clip(&'static [u8]);

macro_rules! recordings {
    ($($name:ident => $file:literal),+ $(,)?) => {
        $(pub(super) const $name: Clip = Clip(include_bytes!(concat!("samples/", $file)));)+
        pub(crate) const SAMPLES: &[(&str, &[u8])] = &[
            $((concat!("crates/workers/src/devices/audio/samples/", $file), $name.0)),+
        ];
    };
}

recordings! {
    CRACK => "crack.pcm",
    SHEET => "sheet.pcm",
    HARD1 => "hard1.pcm", HARD2 => "hard2.pcm",
    WOOD1 => "wood1.pcm", WOOD2 => "wood2.pcm",
    SOFT1 => "soft1.pcm", SOFT2 => "soft2.pcm",
    ALLOY1 => "alloy1.pcm", ALLOY2 => "alloy2.pcm",
    PLANK => "plank.pcm",
    CEMENT => "cement.pcm",
    RAIL => "rail.pcm",
}

pub(super) const HARD: [Clip; 2] = [HARD1, HARD2];
pub(super) const WOOD: [Clip; 2] = [WOOD1, WOOD2];
pub(super) const SOFT: [Clip; 2] = [SOFT1, SOFT2];
pub(super) const ALLOY: [Clip; 2] = [ALLOY1, ALLOY2];

impl Clip {
    fn value(self, frame: usize) -> f32 {
        match self.0.get(frame * 2..) {
            Some(&[lo, hi, ..]) => f32::from(i16::from_le_bytes([lo, hi])) / 32768.,
            _ => 0.,
        }
    }

    pub(super) fn length(self) -> f32 {
        (self.0.len() / 2) as f32
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Cursor spans the bounded, nonnegative frame range of a baked cut"
    )]
    pub(super) fn read(self, position: &mut f32, pitch: f32, dt: f32, repeat: bool) -> f32 {
        let n = self.0.len() / 2;
        if *position >= n as f32 {
            return 0.;
        }
        let i = *position as usize;
        let a = self.value(i);
        let b = self.value(if repeat && i + 1 == n { 0 } else { i + 1 });
        let v = a + (*position - i as f32) * (b - a);
        *position += 24000. * pitch * dt;
        if repeat && *position >= n as f32 {
            *position -= n as f32;
        }
        v
    }
}
