//! Plant traits shared by authoring, Studio packets and the scenery renderer.

/// Eye distance in metres at which a feature `span_m` metres across covers
/// `pixels` pixels on the 1440p reference frame. The frustum multiplies this
/// by the vertical focal length in NDC, including the pilot's zoom.
pub(super) const fn distance(span_m: f32, pixels: f32) -> f32 {
    720. * span_m / pixels
}

// Each group has a private sequence. Editing the branches in a shrub
// cannot move it along a flight line.
pub(super) struct Seed(pub(super) u32);

impl Seed {
    pub(super) fn range(&mut self, min: f32, max: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let unit = f32::from_bits(0x3f80_0000 | (self.0 >> 9)) - 1.;
        min + (max - min) * unit
    }
}

/// The shape of a shoot, independent of the tree's size and leaf colour.
/// Append new variants in packet order. Older packets have two zero words
/// after their broadleaf tag.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
#[repr(u16)]
pub(super) enum Habit {
    Broadleaf,
    Apple,
    Oak,
    Birch,
    Willow,
    Shrub,
    Pine,
    Spruce,
    Blossom,
}

impl Habit {
    pub(super) const ALL: [Self; 9] = [
        Self::Broadleaf,
        Self::Apple,
        Self::Oak,
        Self::Birch,
        Self::Willow,
        Self::Shrub,
        Self::Pine,
        Self::Spruce,
        Self::Blossom,
    ];
}

/// One mesh per species and size band. A one metre apple spur and a ten
/// metre stand should have similar leaves, even at their different scales.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Spread {
    Shoot,
    Small,
    Medium,
    Large,
    Stand,
}

impl Spread {
    pub(super) fn for_span(width: f32) -> Self {
        match width {
            ..1.02 => Self::Shoot,
            ..2.15 => Self::Small,
            ..4.25 => Self::Medium,
            ..7.1 => Self::Large,
            _ => Self::Stand,
        }
    }

    /// Bounds of the expanded primary leaves in unit space. Large plants
    /// have shorter leaves relative to the branch length.
    pub(super) const fn radius(self) -> f32 {
        match self {
            Self::Shoot => 0.63,
            Self::Small => 0.57,
            Self::Medium | Self::Large | Self::Stand => 0.54,
        }
    }

    /// Keep every blade down to 22.5 pixels, then the common subset down
    /// to 14.06. At the final handoff a crown is about 180 pixels wide.
    /// Each fade in foliage.wgsl ends before the CPU retires the indices.
    pub(super) const SUBSET: f32 = 1.6;

    pub(super) fn ranges(width: f32) -> [f32; 2] {
        let leaf_m = (width * 0.058).clamp(0.026, 0.072);
        let detail = distance(leaf_m, 22.5);
        let limit = distance(width, 180.).clamp(detail * Self::SUBSET * 1.23, 16.5);
        [detail, limit]
    }
}
