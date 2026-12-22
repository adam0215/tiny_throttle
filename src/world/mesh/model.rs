//! Local exchange format for Studio. Only plain instance data crosses processes.
use super::{Batch, Instance};

pub struct Model {
    boxes: Vec<Instance>,
    cylinders: Vec<Instance>,
}

impl Model {
    pub fn freestyle() -> Self {
        let mut batch = Batch::default();
        batch.quad();
        Self {
            boxes: batch.parts,
            cylinders: batch.motors,
        }
    }

    pub(in crate::world) fn append_to(&self, batch: &mut Batch, prop_scale: f32) {
        batch.parts.extend_from_slice(&self.boxes);
        batch.motors.extend_from_slice(&self.cylinders);
        if prop_scale == 1. {
            return;
        }
        for item in batch.parts.iter_mut().chain(&mut batch.motors) {
            if (4. ..8.).contains(&item.paint[3]) {
                // Scale the blade around its own motor, leaving hub and arm untouched.
                for (row, pivot) in item.rows.iter_mut().zip(item.pivot).take(2) {
                    let [a, b, c, t] = row;
                    *a *= prop_scale;
                    *b *= prop_scale;
                    *c *= prop_scale;
                    *t = pivot + (*t - pivot) * prop_scale;
                }
            }
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut packet = b"FRO1".to_vec();
        packet.extend(self.boxes.len().to_le_bytes());
        packet.extend_from_slice(bytemuck::cast_slice(&self.boxes));
        packet.extend_from_slice(bytemuck::cast_slice(&self.cylinders));
        packet
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let invalid = "Invalid Studio model";
        let data = bytes.strip_prefix(b"FRO1").ok_or(invalid)?;
        let (count, data) = data.split_first_chunk().ok_or(invalid)?;
        let size = size_of::<Instance>();
        if data.is_empty() || data.len() > 16 * 1024 * 1024 || !data.len().is_multiple_of(size) {
            return Err(invalid);
        }
        let offset = usize::from_le_bytes(*count)
            .checked_mul(size)
            .ok_or(invalid)?;
        let (boxes, cylinders) = data.split_at_checked(offset).ok_or(invalid)?;
        if data
            .as_chunks::<4>()
            .0
            .iter()
            .any(|v| !bytemuck::pod_read_unaligned::<f32>(v).is_finite())
        {
            return Err(invalid);
        }
        let read = |items: &[u8]| {
            items
                .chunks_exact(size)
                .map(bytemuck::pod_read_unaligned)
                .collect()
        };
        Ok(Self {
            boxes: read(boxes),
            cylinders: read(cylinders),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_model_roundtrips_and_rejects_partial_updates() -> Result<(), &'static str> {
        let mut data = Model::freestyle().encode();
        assert_eq!(Model::decode(&data)?.encode(), data);
        data.pop();
        assert!(Model::decode(&data).is_err());
        Ok(())
    }
}
