use super::*;

#[cfg(feature = "studio")]
#[test]
fn authored_distance_preserves_the_finish_envelope_and_silhouette() -> Result<(), String> {
    let panel = |detail| {
        let point = |x, y| Vertex {
            point: [x, y, 0.],
            normal: [0., 0., 1.],
            ambient: 0.75,
        };
        let mut mesh = Mesh {
            vertices: vec![
                point(-0.5, -0.5),
                point(0.5, -0.5),
                point(0.5, 0.5),
                point(-0.5, 0.5),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        };
        if detail {
            mesh.vertices.push(point(0., 0.));
            mesh.triangles = vec![[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
        }
        Pack {
            parts: vec![Part::new([1.; 4], mesh.clone(), mesh)],
            size: [1., 1., 0.001],
            proxies: vec![],
        }
    };
    let source = panel(true);
    let mut simple = panel(false);
    let bake = |p: &Pack| source.bake_distance_with(Some(p));
    let bytes = bake(&simple)?;
    let projected = source.distance_meshes(&bytes)?;
    let part = simple.parts.first_mut().ok_or("missing panel")?;
    assert_eq!(projected.first().and_then(Option::as_ref), Some(&part.near));
    part.paint[3] = 4.;
    assert!(bake(&simple).is_err());
    for changed in [0.2, 0.51] {
        let mut simple = panel(false);
        let part = simple.parts.first_mut().ok_or("missing panel")?;
        part.near
            .vertices
            .first_mut()
            .ok_or("missing corner")?
            .point[0] = -changed;
        assert!(bake(&simple).is_err());
    }
    simple.parts.clear();
    assert!(bake(&simple).is_err());
    Ok(())
}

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
fn packed_extents_match_all_twenty_six_silhouette_directions() -> Result<(), &'static str> {
    let bytes = include_bytes!("../../../../art/tractor.fmp");
    let editable = Pack::decode(bytes)?;
    let mut worst = 0f32;
    for part in &editable.parts {
        for axis in directions() {
            let change = support(&part.near, axis) - support(&part.far, axis);
            worst = worst.max(change.abs());
        }
    }
    assert!(worst > 0.);
    assert_eq!(editable.outline_error_m(), worst);
    assert_eq!(Pack::view(bytes)?.outline_error_m(), worst);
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

#[test]
fn atlas_scales_charts_with_geometry_and_preserves_winding() -> Result<(), &'static str> {
    let v = |x, y| Vertex {
        point: [x, y, 0.],
        normal: [0., 0., 1.],
        ambient: 1.,
    };
    let mesh = Mesh {
        vertices: vec![v(0., 0.), v(1., 0.), v(0., 1.), v(0.1, 0.), v(0., 0.1)],
        triangles: vec![[0, 1, 2], [0, 3, 4]],
    };
    let p = Pack {
        parts: vec![Part::new([1.; 4], mesh, Mesh::default())],
        size: [1., 1., 0.001],
        proxies: vec![],
    };
    let atlas = p.atlas(true);
    let area = |[[ax, ay], [bx, by], [cx, cy]]: [[f32; 2]; 3]| {
        (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
    };
    let large = area(atlas.uv(0).ok_or("large chart")?);
    let small = area(atlas.uv(1).ok_or("small chart")?);
    assert!(large > 4. * small && small > 0.);
    Ok(())
}

#[test]
fn catalogue_borrows_unaligned_faces_and_vertices() -> Result<(), &'static str> {
    // One face leaves the next level two bytes off a four-byte boundary.
    let mut bytes = b"FMP1".to_vec();
    bytes.extend([2., 2., 1.].map(f32::to_le_bytes).concat());
    bytes.extend([1, 0].map(u32::to_le_bytes).concat());
    bytes.extend([1., 0.5, 0.25, 3.].map(f32::to_le_bytes).concat());
    for x in [1., 0.75] {
        bytes.extend([3, 1].map(u32::to_le_bytes).concat());
        for [u, v] in [[-1., 0.], [x, 0.], [0., 1.]] {
            bytes.extend([u, v, 0., 0., 0., 1., 0.5].map(f32::to_le_bytes).concat());
        }
        bytes.extend([0, 1, 2].map(u16::to_le_bytes).concat());
    }
    let pack = Pack::view(&bytes)?;
    let part = pack.parts.first().ok_or("missing colour")?;
    assert_eq!(part.center, [0., 0.5, 0.]);
    assert_eq!(part.size, [2., 1., 0.001]);
    assert_eq!(
        part.far.vertex(1).ok_or("missing corner")?.point,
        [0.75, 0., 0.]
    );
    assert!(part.near.vertex(3).is_none());
    assert_eq!(pack.outline_error_m(), 0.25);
    for mesh in [part.near, part.far] {
        let span = bytes.as_ptr_range();
        assert!(span.contains(&mesh.vertices.as_ptr().cast()));
        assert!(span.contains(&mesh.triangles.as_ptr().cast()));
        assert!(mesh.triangles().eq([[0, 1, 2]]));
    }
    let editable = Pack::decode(&bytes)?;
    assert_eq!(editable.outline_error_m(), pack.outline_error_m());
    for len in 0..bytes.len() {
        assert!(Pack::view(bytes.split_at(len).0).is_err());
    }
    // First point, normal, lighting, repeated and out-of-range indices.
    for (offset, word) in [
        (48, f32::NAN.to_bits()),
        (60, 1f32.to_bits()),
        (72, 1.5f32.to_bits()),
        (132, 0),
        (132, 3),
    ] {
        let mut bad = bytes.clone();
        bad.get_mut(offset..offset + 4)
            .ok_or("test offset")?
            .copy_from_slice(&word.to_le_bytes());
        assert!(Pack::view(&bad).is_err());
        assert!(Pack::decode(&bad).is_err());
    }
    Ok(())
}
