use super::*;

#[test]
fn embedded_model_is_bounded_and_lods_have_independent_uvs() -> Result<(), &'static str> {
    let bytes = include_bytes!("../../../../art/tractor.fmp");
    let p = Pack::decode(bytes)?;
    assert!(p.proxies.iter().any(|b| b.round));
    let near: usize = p.parts.iter().map(|m| m.near.triangles.len()).sum();
    let far: usize = p.parts.iter().map(|m| m.far.triangles.len()).sum();
    assert!(near > 5_000 && far * 2 < near, "triangles {near} -> {far}");
    for (detail, count) in [(true, near), (false, far)] {
        let atlas = p.atlas(detail);
        assert!(atlas.uv(count).is_none());
        let mut cells = std::collections::BTreeSet::new();
        for id in 0..count {
            let [a, b, c] = atlas.uv(id).ok_or("missing uv")?;
            assert!(a[0] > 0. && a[1] > 0. && b[0] < 1. && c[1] < 1.);
            assert!(cells.insert((a[0].to_bits(), a[1].to_bits())));
        }
    }
    Ok(())
}

#[test]
fn invalid_lengths_nan_and_out_of_range_indices_are_rejected() {
    let bytes = include_bytes!("../../../../art/tractor.fmp");
    for size in [0, 4, 19, 64, bytes.len() - 1] {
        assert!(Pack::decode(bytes.split_at(size).0).is_err());
    }
    for (at, value) in [(4, f32::NAN.to_bits()), (16, u32::MAX), (44, u32::MAX)] {
        let mut broken = bytes.to_vec();
        if let Some(word) = broken.get_mut(at..at + 4) {
            word.copy_from_slice(&value.to_le_bytes());
        }
        assert!(Pack::decode(&broken).is_err());
    }
}
