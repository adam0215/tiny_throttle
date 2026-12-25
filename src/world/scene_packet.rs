//! A Studio reload replaces the authored shapes and their contacts together.
//! Terrain, start points and probes belong to the executable. Reject a mixed
//! generation instead of placing new geometry on a stale height field.
use super::{Batch, Shape, Surface, asset};
use crate::world::foliage::Habit;
use crate::world::{Place, World, blueprint::Scene};
use bytemuck::{Pod, Zeroable};
use frottle_flight::{Fixture, Obstacle};
use glam::{Quat, Vec3};
use std::hash::{DefaultHasher, Hasher};
use std::sync::Arc;

const INVALID: &str = "Invalid Studio scenery";
const HEADER: &[u8] = b"FRS1";

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Pose {
    center: [f32; 3],
    size: [f32; 3],
    rotation: [f32; 4],
}

impl Pose {
    fn valid(self) -> bool {
        self.center.iter().all(|n| n.abs() < 1e4)
            && self.size.iter().all(|&n| n > 0. && n < 1e4)
            && Quat::from_array(self.rotation).is_normalized()
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Painted {
    pose: Pose,
    paint: [f32; 4],
    shape: u32,
    part: [u16; 2],
}

impl From<Surface> for Painted {
    fn from(s: Surface) -> Self {
        let (shape, part) = match s.shape {
            Shape::Block => (0, [0; 2]),
            Shape::Cylinder => (1, [0; 2]),
            Shape::Sphere => (2, [0; 2]),
            Shape::Hex => (3, [0; 2]),
            Shape::Gable => (4, [0; 2]),
            Shape::Crown => (5, [0; 2]),
            Shape::Imported(model, group) => (6, [model, group]),
            Shape::Leaves(habit) => (7, [habit as u16, 0]),
            Shape::Needles => (8, [0; 2]),
            Shape::Bough => (9, [0; 2]),
            Shape::Tuft => (10, [0; 2]),
            Shape::Reed { head } => (11, [u16::from(head), 0]),
        };
        Self {
            pose: Pose {
                center: s.center.into(),
                size: s.size.into(),
                rotation: s.rotation.into(),
            },
            paint: s.paint,
            shape,
            part,
        }
    }
}

impl Painted {
    fn decode(self) -> Result<Surface, &'static str> {
        let [model, group] = self.part;
        let shape = match self.shape {
            0 => Shape::Block,
            1 => Shape::Cylinder,
            2 => Shape::Sphere,
            3 => Shape::Hex,
            4 => Shape::Gable,
            5 => Shape::Crown,
            6 if asset::part(model, group).is_some() => Shape::Imported(model, group),
            7 if group == 0 => Shape::Leaves(*Habit::ALL.get(usize::from(model)).ok_or(INVALID)?),
            8 => Shape::Needles,
            9 => Shape::Bough,
            10 => Shape::Tuft,
            11 if model <= 1 && group == 0 => Shape::Reed { head: model != 0 },
            _ => return Err(INVALID),
        };
        let [r, g, b, tag] = self.paint;
        if !self.pose.valid()
            || ![r, g, b].iter().all(|v| (0.0..=1.0).contains(v))
            || !(0.0..=29.0).contains(&tag)
            || tag.fract() != 0.
        {
            return Err(INVALID);
        }
        Ok(Surface {
            center: self.pose.center.into(),
            size: self.pose.size.into(),
            rotation: Quat::from_array(self.pose.rotation),
            paint: self.paint,
            cylinder: matches!(
                shape,
                Shape::Cylinder
                    | Shape::Crown
                    | Shape::Leaves(_)
                    | Shape::Needles
                    | Shape::Bough
                    | Shape::Hex
                    | Shape::Imported(..)
            ),
            shape,
        })
    }
}

/// Keep this check off the draw path. Studio only computes it on the first
/// live edit, then carries it forward with each accepted revision.
fn base_revision() -> u64 {
    let mut hash = DefaultHasher::new();
    for place in Place::ALL {
        hash.write(bytemuck::cast_slice(place.starts()));
        hash.write(bytemuck::bytes_of(&place.probes()));
        if place == Place::Blueprint {
            continue;
        }
        let pitch = place.pitch();
        for y in -256i16..=256 {
            for x in -256i16..=256 {
                let (x, y) = (f32::from(x) * pitch, f32::from(y) * pitch);
                hash.write_u32(place.ground(x, y).to_bits());
                hash.write(bytemuck::bytes_of(&place.biome(x, y)));
            }
        }
    }
    hash.finish()
}

#[derive(Default, Clone)]
pub(in crate::world) struct Revisions {
    scenes: Option<Arc<[Scene]>>,
    base: Option<u64>,
    pub(in crate::world) dirty: bool,
}

impl Revisions {
    pub(in crate::world) fn scene(&self, place: Place) -> Scene {
        let Some(data) = self.scenes.as_ref().and_then(|all| all.get(place as usize)) else {
            return Scene::at(place);
        };
        Scene {
            place,
            batch: Batch {
                surfaces: data.batch.surfaces.clone(),
            },
            obstacles: data.obstacles.clone(),
            fixtures: data.fixtures.clone(),
        }
    }

    fn stage(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        let mut reader = Reader(bytes.strip_prefix(HEADER).ok_or(INVALID)?);
        if reader.take::<u64>()? != *self.base.get_or_insert_with(base_revision) {
            return Err(
                "Terrain, launches or probes changed. Restart Studio to load this revision.",
            );
        }
        let mut scenes = Vec::with_capacity(Place::ALL.len());
        for place in Place::ALL {
            scenes.push(reader.scene(place)?);
        }
        if !reader.0.is_empty() {
            return Err(INVALID);
        }
        self.scenes = Some(scenes.into());
        self.dirty = true;
        Ok(())
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<T: Pod>(&mut self) -> Result<T, &'static str> {
        let (data, tail) = self.0.split_at_checked(size_of::<T>()).ok_or(INVALID)?;
        self.0 = tail;
        Ok(bytemuck::pod_read_unaligned(data))
    }

    fn scene(&mut self, place: Place) -> Result<Scene, &'static str> {
        let [id, faces, boxes, fixtures] = self.take::<[u32; 4]>()?;
        if id != u32::from(place as u8)
            || !(1..=100_000).contains(&faces)
            || boxes > faces
            || fixtures > faces
        {
            return Err(INVALID);
        }
        let mut scene = Scene {
            place,
            ..Scene::default()
        };
        scene.batch.surfaces.reserve_exact(faces as usize);
        for _ in 0..faces {
            scene.batch.add(self.take::<Painted>()?.decode()?);
        }
        for _ in 0..boxes {
            let [min, max] = self.take::<[[f32; 3]; 2]>()?;
            if !Vec3::from_array(min).cmplt(max.into()).all()
                || !min.into_iter().chain(max).all(|n| n.abs() < 1e4)
            {
                return Err(INVALID);
            }
            scene.obstacles.push(Obstacle { min, max });
        }
        for _ in 0..fixtures {
            let pose = self.take::<Pose>()?;
            let round = self.take::<u32>()?;
            if !pose.valid() || round > 1 {
                return Err(INVALID);
            }
            scene.fixtures.push(
                Fixture::new(pose.center, pose.size, pose.rotation, round != 0).ok_or(INVALID)?,
            );
        }
        Ok(scene)
    }
}

fn append(bytes: &mut Vec<u8>, scene: Scene) {
    let count = |n| u32::try_from(n).unwrap_or(u32::MAX);
    bytes.extend(bytemuck::bytes_of(&[
        u32::from(scene.place as u8),
        count(scene.batch.surfaces.len()),
        count(scene.obstacles.len()),
        count(scene.fixtures.len()),
    ]));
    for face in scene.batch.surfaces() {
        bytes.extend(bytemuck::bytes_of(&Painted::from(face)));
    }
    for b in scene.obstacles {
        bytes.extend(bytemuck::bytes_of(&[b.min, b.max]));
    }
    for fixture in scene.fixtures {
        let (center, size, rotation, round) = fixture.pose();
        bytes.extend(bytemuck::bytes_of(&Pose {
            center,
            size,
            rotation,
        }));
        bytes.extend(u32::from(round).to_ne_bytes());
    }
}

impl World {
    /// Called by the offline scenery producer in a worker process.
    pub fn export_scenery() -> Vec<u8> {
        let mut bytes = HEADER.to_vec();
        bytes.extend(base_revision().to_ne_bytes());
        for place in Place::ALL {
            append(&mut bytes, Scene::at(place));
        }
        bytes
    }

    /// The inspector applies a valid replacement on its next bake, so the
    /// active placements and the authored world enter one lighting revision.
    pub fn stage_scenery(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        self.revisions.stage(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_leaf_packets_and_authored_growth_habits_decode_without_moving_the_crown()
    -> Result<(), &'static str> {
        let mut batch = Batch::default();
        let size = Vec3::new(1.7, 1.8, 1.3);
        batch.crown(Vec3::Y, size, [0.2, 0.3, 0.1, 22.]);
        let mut packet = Painted::from(batch.surfaces().next().ok_or(INVALID)?);
        assert_eq!((packet.shape, packet.part), (7, [0; 2]));
        for habit in Habit::ALL {
            packet.part = [habit as u16, 0];
            let surface = packet.decode()?;
            assert_eq!(surface.shape, Shape::Leaves(habit));
            assert_eq!((surface.center, surface.size), (Vec3::Y, size));
            assert_eq!(Painted::from(surface).part, packet.part);
        }
        packet.part = [u16::MAX, 0];
        assert!(packet.decode().is_err());
        Ok(())
    }

    #[test]
    fn scenery_reloads_atomically_across_all_environments() -> Result<(), &'static str> {
        let mut state = Revisions::default();
        let data = World::export_scenery();
        state.stage(&data)?;
        let mut roundtrip = Vec::new();
        for place in Place::ALL {
            append(&mut roundtrip, state.scene(place));
        }
        let (_, contents) = data
            .split_at_checked(HEADER.len() + size_of::<u64>())
            .ok_or(INVALID)?;
        assert_eq!(roundtrip.len(), contents.len());
        assert!(roundtrip == contents);
        state.dirty = false;
        let previous = state.scenes.clone().ok_or(INVALID)?;
        assert!(state.stage(data.split_at(data.len() - 1).0).is_err());
        let mut broken = data;
        let first = HEADER.len() + size_of::<u64>() + size_of::<[u32; 4]>();
        broken
            .get_mut(first..first + 4)
            .ok_or(INVALID)?
            .copy_from_slice(&f32::NAN.to_ne_bytes());
        assert!(state.stage(&broken).is_err());
        assert!(!state.dirty);
        assert!(Arc::ptr_eq(&previous, &state.scenes.ok_or(INVALID)?));
        Ok(())
    }
}
