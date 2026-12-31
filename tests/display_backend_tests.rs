#[path = "../core/display/mod.rs"]
mod display;

use display::{DisplayBackendKind, DisplayCapabilities, DisplayOutput, DisplayOutputBackend, FbdevBackend};

#[test]
fn fbdev_backend_enumerates_one_valid_primary_scanout_candidate() {
    let backend = FbdevBackend::new(1280, 800, 5120, 32);
    let mut outputs = [DisplayOutput::EMPTY; 2];
    assert_eq!(backend.kind(), DisplayBackendKind::Fbdev);
    assert_eq!(backend.capabilities(), DisplayCapabilities::FBDEV);
    assert_eq!(backend.enumerate(&mut outputs), 1);
    assert_eq!(outputs[0].id, 0);
    assert_eq!((outputs[0].width, outputs[0].height), (1280, 800));
    assert_eq!(outputs[0].stride, 5120);
    assert_eq!(outputs[0].bits_per_pixel, 32);
    assert_eq!(outputs[0].backend, DisplayBackendKind::Fbdev);
    assert!(outputs[0].is_valid());
    assert_eq!(outputs[1], DisplayOutput::EMPTY);
}

#[test]
fn fbdev_backend_reports_hardware_capabilities_honestly() {
    let caps = FbdevBackend::new(1024, 768, 4096, 32).capabilities();
    assert!(!caps.modesetting);
    assert!(!caps.hotplug_events);
    assert!(!caps.multiple_outputs);
    assert!(!caps.hardware_cursor);
}

#[test]
fn fbdev_backend_rejects_invalid_modes_and_empty_output_storage() {
    let mut outputs = [DisplayOutput::EMPTY; 1];
    assert_eq!(FbdevBackend::new(0, 768, 4096, 32).enumerate(&mut outputs), 0);
    assert_eq!(FbdevBackend::new(1024, 0, 4096, 32).enumerate(&mut outputs), 0);
    assert_eq!(FbdevBackend::new(1024, 768, 100, 32).enumerate(&mut outputs), 0);
    assert_eq!(FbdevBackend::new(1024, 768, 4096, 8).enumerate(&mut outputs), 0);
    assert_eq!(FbdevBackend::new(u32::MAX, 768, u32::MAX, 32).enumerate(&mut outputs), 0);
    assert_eq!(FbdevBackend::new(1024, 768, 4096, 32).enumerate(&mut []), 0);
}

#[test]
fn output_validation_rejects_stride_overflow_and_accepts_padding() {
    let mut output = DisplayOutput {
        id: 0,
        width: 1024,
        height: 768,
        stride: 4200,
        bits_per_pixel: 32,
        backend: DisplayBackendKind::Fbdev,
        capabilities: DisplayCapabilities::FBDEV,
    };
    assert!(output.is_valid());
    output.width = u32::MAX;
    output.stride = u32::MAX;
    assert!(!output.is_valid());
}
