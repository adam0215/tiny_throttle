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
