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
