//! Immutable 24 kHz mono samples. The offline baker handles EQ, trimming,
//! loudness matching and loop seams. The callback only interpolates PCM.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Clip(&'static [u8]);

pub(super) const ROTOR: Clip = Clip(include_bytes!("samples/rotor.pcm"));
pub(super) const CRACK: Clip = Clip(include_bytes!("samples/crack.pcm"));
pub(super) const SHEET: Clip = Clip(include_bytes!("samples/sheet.pcm"));
pub(super) const HARD: [Clip; 2] = [
    Clip(include_bytes!("samples/hard1.pcm")),
    Clip(include_bytes!("samples/hard2.pcm")),
];
pub(super) const WOOD: [Clip; 2] = [
    Clip(include_bytes!("samples/wood1.pcm")),
    Clip(include_bytes!("samples/wood2.pcm")),
];
pub(super) const SOFT: [Clip; 2] = [
    Clip(include_bytes!("samples/soft1.pcm")),
    Clip(include_bytes!("samples/soft2.pcm")),
];
pub(super) const ALLOY: [Clip; 2] = [
    Clip(include_bytes!("samples/alloy1.pcm")),
    Clip(include_bytes!("samples/alloy2.pcm")),
];
pub(super) const PLANK: Clip = Clip(include_bytes!("samples/plank.pcm"));
pub(super) const CEMENT: Clip = Clip(include_bytes!("samples/cement.pcm"));
pub(super) const RAIL: Clip = Clip(include_bytes!("samples/rail.pcm"));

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
