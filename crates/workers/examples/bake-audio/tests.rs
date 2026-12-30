use super::*;

// The original SciPy and NumPy recipe produced these PCM sizes and CRCs
// independently of the filter implementation. Keep four ms of silence
// before each impact to cover the trigger and the one ms of pre-roll.
#[test]
fn all_thirteen_cuts_match_the_original_pcm() -> io::Result<()> {
    let goldens = [
        (5208, 0xcb26c5a2),
        (5688, 0x753bb5ea),
        (5931, 0x78cc04ca),
        (6411, 0x4d154225),
        (6415, 0x05db0676),
        (7855, 0x949ae503),
        (5928, 0xaacae1bc),
        (5688, 0x07c5897e),
        (7852, 0x7799ab65),
        (4297, 0x4a7e32e1),
        (41280, 0xe94850a4),
        (52080, 0xad275597),
        (27120, 0xa99de657),
    ];
    for (cut, (size, expected)) in CUTS.into_iter().zip(goldens) {
        let scrape = matches!(cut.name, "cement" | "plank" | "rail");
        let mut state = cut.source;
        let mut noise = vec![0.; cut.range().len()];
        for (i, sample) in noise.iter_mut().enumerate() {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            if scrape || i >= 96 {
                *sample = f32::from_bits(0x3f800000 | (state >> 9)) * 2. - 3.;
            }
        }
        let clip = recipe::bake(&cut, &noise)?;
        let mut crc = !0u32;
        for &byte in &clip.bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ if crc & 1 == 0 { 0 } else { 0xedb88320 };
            }
        }
        assert_eq!(
            (clip.bytes.len(), !crc),
            (size * 2, expected),
            "{}",
            cut.name
        );
        if scrape {
            assert!((clip.rms - 0.19).abs() < 1e-12);
        } else {
            assert!(clip.peak <= 0.900001 && clip.rms <= 0.22);
            assert!(clip.bytes.starts_with(&[0, 0]) && clip.bytes.ends_with(&[0, 0]));
        }
    }
    Ok(())
}

#[test]
fn incomplete_silent_and_corrupt_takes_are_rejected() {
    for cut in &CUTS {
        let mut input = vec![0.; cut.range().len()];
        assert!(recipe::bake(cut, &input).is_err());
        input.fill(f32::NAN);
        assert!(recipe::bake(cut, &input).is_err());
        assert!(recipe::bake(cut, &[1.; 72]).is_err());
    }
}

#[test]
fn reject_missing_or_ambiguous_masters_before_decoding() -> io::Result<()> {
    let root = env::temp_dir().join(format!("frottle-masters-{}", std::process::id()));
    fs::create_dir(&root)?;
    fs::create_dir(root.join("556648__directory"))?;
    fs::write(root.join("556648__original.wav"), [])?;
    assert!(prepare(&root, |_, _| unreachable!("missing source")).is_err());
    for id in [238897, 262516, 332036, 422431, 104013] {
        fs::write(root.join(format!("{id}__cut.wav")), [])?;
    }
    fs::write(root.join("556648__copy.wav"), [])?;
    assert!(prepare(&root, |_, _| unreachable!("duplicate source")).is_err());
    fs::remove_file(root.join("556648__copy.wav"))?;
    let result = prepare(&root, |_, _| Ok(vec![0; 31]));
    assert!(result.is_err());
    fs::remove_dir_all(root)
}

#[test]
fn a_centred_impulse_keeps_its_timing() {
    let mut samples = [0.; 513];
    samples[256] = 1.;
    let passed = filter::equalize(&samples, [80, 8900]);
    let peak = passed
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
    assert_eq!(peak.map(|(i, _)| i), Some(256));
    let dc = filter::equalize(&[1.; 513], [80, 8900]);
    assert!(dc.iter().all(|v| v.abs() < 1e-10));
}
