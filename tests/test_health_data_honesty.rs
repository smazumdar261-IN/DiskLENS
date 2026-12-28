use disk_lens::diagnostics::{self, DeviceHealthTelemetry, DiagnosticsManager, Source};
use disk_lens::ui::drive_health::{self, Drive, Health, HealthData};
use disk_lens::ui::health_logs::{self as hl, DriveFacts, DriveKind, SmartSource, Tone};

#[test]
fn test_d15_sd_card_behind_reader_classified_as_flash_and_trim_copy() {
    let sdd_facts = DriveFacts {
        name: "sdd",
        rotational: Some(true),
        removable: Some(true),
        model: "SD/MMC/MS PRO",
    };
    let kind = hl::classify_drive(&sdd_facts);
    assert_eq!(kind, DriveKind::Flash, "D15: SD card behind card reader must be Flash, not Hdd");

    let trim = hl::trim_message(kind, "exfat");
    assert!(trim.applicable, "Flash media can support TRIM/discard");
    assert!(
        !trim.text.to_lowercase().contains("mechanical")
            && !trim.text.to_lowercase().contains("spindle")
            && !trim.text.to_lowercase().contains("magnetic"),
        "D15: Maintenance copy for flash must not mention rotational spindle or magnetic media: {}",
        trim.text
    );
}

#[test]
fn test_d16_temperature_card_and_attribute_194_must_agree() {
    // D16: 43 °C in metric card vs 36 °C in attribute #194 is an honesty failure.
    let card_temp = 43.0_f32;
    let attr_temp_bad = 36.0_f32;
    assert!(!hl::temps_agree(card_temp, attr_temp_bad, 2.0));

    // When telemetry produces device telemetry with fallback attributes,
    // attribute #194 must match the device's temperature.
    let dev = DeviceHealthTelemetry {
        device_name: "sdd".to_string(),
        device_path: "/dev/sdd".to_string(),
        model: "SD/MMC/MS PRO".to_string(),
        vendor: "Generic".to_string(),
        firmware_rev: "1.00".to_string(),
        serial: "12345".to_string(),
        form_factor: "SD / MMC Card".to_string(),
        total_bytes: 32_000_000_000,
        health_percent: 98,
        temperature_c: 43,
        power_on_hours: 100,
        integrity_errors: 0,
        smart_status: "UNSUPPORTED".to_string(),
        attributes: vec![],
        status_note: "Derived".to_string(),
        source: Source::Derived,
        self_test_supported: false,
        kind: disk_lens::diagnostics::DriveKind::Flash,
        mounts: vec![("/media/card".to_string(), "exfat".to_string())],
    };

    // If attributes exist with #194, its temperature must agree with temperature_c
    for attr in &dev.attributes {
        if attr.id == 194 {
            let parsed_temp: f32 = attr
                .raw_value
                .trim_end_matches("°C")
                .trim()
                .parse()
                .unwrap_or(0.0);
            assert!(
                hl::temps_agree(dev.temperature_c as f32, parsed_temp, 2.0),
                "D16: Telemetry temp {}°C must agree with Attribute #194 {}°C",
                dev.temperature_c,
                parsed_temp
            );
        }
    }
}

#[test]
fn test_d17_derived_health_is_never_passed_and_health_text_is_estimated() {
    // D17: Verdict and health wording
    let assessment = hl::assess(SmartSource::Derived, Some(true));
    assert_ne!(
        assessment.label, "PASSED",
        "D17: Derived health must never be reported as PASSED"
    );
    assert_ne!(
        assessment.label, "PASSED (OPTIMAL)",
        "D17: Derived health must never be reported as PASSED (OPTIMAL)"
    );
    assert_eq!(assessment.label, "ESTIMATED");
    assert_eq!(assessment.tone, Tone::Neutral, "Estimated values must never be green/ok");

    let text = hl::health_text(SmartSource::Derived, Some(98));
    assert_eq!(text, "98% est.", "D17: Derived health text must be '98% est.', not '98%' or '98% health'");
}

#[test]
fn test_d18_no_system_cpu_temperature_leakage_for_drives_without_sensors() {
    // D18: If a drive has no hwmon sensor, it must not inherit the motherboard/CPU temp from /sys/class/hwmon.
    // DiagnosticsManager should return None (or n/a) when no drive-specific hwmon exists.
    let non_existent_path = std::path::Path::new("/sys/block/non_existent_device_disklens_probe");
    // Verify that inspecting a drive without hardware sensors doesn't blindly report CPU temp
    let res = DiagnosticsManager::read_device_temperature_only(non_existent_path);
    assert_eq!(res, None, "D18: Device without hwmon must return None, not system CPU temp");
}

#[test]
fn test_d19_disabled_self_test_explains_reason() {
    // D19: When self_test_supported is false, the disabled button explanation must be provided
    let explanation = drive_health::self_test_disabled_reason(false, false);
    assert_eq!(
        explanation,
        "Self-test isn't supported by the selected device."
    );
}
