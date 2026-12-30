use std::process::Command;

#[test]
fn same_recording_yields_the_same_trace() -> Result<(), Box<dyn std::error::Error>> {
    let replay = || {
        Command::new(env!("CARGO_BIN_EXE_frottle-lab"))
            .args(["trace", "../../scenarios/gap.json"])
            .output()
    };
    let first = replay()?;
    assert!(first.status.success());
    assert_eq!(first.stdout, replay()?.stdout);
    let output = String::from_utf8(first.stdout)?;
    let samples = output
        .lines()
        .map(serde_json::from_str::<serde_json::Value>)
        .collect::<Result<Vec<_>, _>>()?;
    let end = samples.last().ok_or("missing summary")?;
    assert_eq!(end.get("ok"), Some(&serde_json::json!(true)));
    assert_eq!(
        samples.len(),
        usize::try_from(
            end.get("ticks")
                .and_then(|n| n.as_u64())
                .ok_or("missing ticks")?
        )? + 1
    );
    Ok(())
}

#[test]
fn bad_input_returns_json_and_a_failure_status() -> Result<(), Box<dyn std::error::Error>> {
    let result = Command::new(env!("CARGO_BIN_EXE_frottle-lab"))
        .args(["check", "Cargo.toml"])
        .output()?;
    assert!(!result.status.success());
    let json: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    assert_eq!(json.get("ok"), Some(&serde_json::json!(false)));
    Ok(())
}

#[test]
fn freestyle_trace_is_repeatable_and_includes_actuator_data()
-> Result<(), Box<dyn std::error::Error>> {
    let replay = || {
        Command::new(env!("CARGO_BIN_EXE_frottle-lab"))
            .args(["trace", "../../scenarios/freestyle.json"])
            .output()
    };
    let first = replay()?;
    assert!(first.status.success());
    assert_eq!(first.stdout, replay()?.stdout);
    let output = String::from_utf8(first.stdout)?;
    let sample: serde_json::Value =
        serde_json::from_str(output.lines().next().ok_or("missing first tick")?)?;
    let rpm = sample
        .pointer("/quad/rpm")
        .and_then(|v| v.as_array())
        .ok_or("missing RPM")?;
    assert_eq!(rpm.len(), 4);
    let mut motors = rpm.iter().filter_map(|v| v.as_f64());
    let left = motors.next().ok_or("front left")?;
    let right = motors.next().ok_or("front right")?;
    assert!(
        left > right,
        "right roll requires more left lift at zero throttle"
    );
    Ok(())
}

#[test]
fn closing_the_trace_reader_does_not_panic() -> Result<(), Box<dyn std::error::Error>> {
    let (reader, writer) = std::io::pipe()?;
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_frottle-lab"))
        .args(["trace", "../../scenarios/freestyle.json"])
        .stdout(writer)
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    Ok(())
}

#[test]
fn completed_ticks_precede_a_late_error_but_malformed_data_never_starts()
-> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join(format!("frottle-segment-{}.json", std::process::id()));
    let trace = |last: &str| -> Result<_, Box<dyn std::error::Error>> {
        let start = r#"{"name":"late","position_m":[0,0,1],"segments":[{"ticks":3,"throttle":0},"#;
        std::fs::write(&path, format!("{start}{last}]}}"))?;
        let result = Command::new(env!("CARGO_BIN_EXE_frottle-lab"))
            .arg("trace")
            .arg(&path)
            .output()?;
        std::fs::remove_file(&path)?;
        assert_eq!(result.status.code(), Some(1));
        let text = String::from_utf8(result.stdout)?;
        Ok(text
            .lines()
            .map(serde_json::from_str::<serde_json::Value>)
            .collect::<Result<Vec<_>, _>>()?)
    };
    let late = trace(r#"{"ticks":0,"throttle":0,"expect":{"up":[0,0,1]}}"#)?;
    assert_eq!(late.len(), 4);
    assert_eq!(
        late.get(2).and_then(|v| v.get("tick")),
        Some(&serde_json::json!(3))
    );
    assert_eq!(
        late.last().and_then(|v| v.get("ok")),
        Some(&serde_json::json!(false))
    );
    let invalid = trace(r#"{"ticks":1,"throttle":0,"expect":{"up":[0,0]}}"#)?;
    assert_eq!(invalid.len(), 1);
    assert_eq!(
        invalid.first().and_then(|v| v.get("ok")),
        Some(&serde_json::json!(false))
    );
    Ok(())
}
