use super::in_graphics_driver;

fn trace(frames: &[&str]) -> String {
    let mut t = String::from("\n[PLANTAGE] RustMusic 0.5.6 : signal SIGSEGV (acces memoire invalide), fil \"rustmusic\"\n");
    for f in frames {
        t.push_str(f);
        t.push('\n');
    }
    t + "[PLANTAGE] fin de la trace\n"
}

/// Trace de #98 : Mesa Intel (Vulkan) en plein milieu de la session.
#[test]
fn vulkan_driver_crash_is_recognised() {
    let t = trace(&[
        "/usr/bin/rustmusic(+0x3ed2a82) [0x61aa171d6a82]",
        "/usr/lib/x86_64-linux-gnu/libc.so.6(+0x45cb0) [0x71e32b445cb0]",
        "/usr/lib/x86_64-linux-gnu/libvulkan_intel.so(+0x6f71f) [0x71e32086f71f]",
        "[0x71e300000000]",
    ]);
    assert!(in_graphics_driver(&t));
}

#[test]
fn other_graphics_drivers_are_recognised() {
    for lib in [
        "/usr/lib/x86_64-linux-gnu/libnvidia-glcore.so.550.54(+0x1234) [0x1]",
        "/usr/lib/x86_64-linux-gnu/dri/iris_dri.so(+0x1234) [0x1]",
        "/usr/lib/x86_64-linux-gnu/libgallium-25.0.so(+0x1234) [0x1]",
        "3   AGXMetalG13X    0x00000001a2b3c4d5 _ZN3AGX + 52",
    ] {
        assert!(in_graphics_driver(&trace(&["/usr/bin/rustmusic(+0x1) [0x1]", lib])), "{lib}");
    }
}

/// Plantage ailleurs (audio, base) : le rendu GPU n'y est pour rien.
#[test]
fn crash_outside_graphics_drivers_is_ignored() {
    let t = trace(&[
        "/usr/bin/rustmusic(+0x3ed2a82) [0x61aa171d6a82]",
        "/usr/lib/x86_64-linux-gnu/libc.so.6(+0x45cb0) [0x71e32b445cb0]",
        "/usr/lib/x86_64-linux-gnu/libasound.so.2(+0x5a1b2) [0x71e32086f71f]",
    ]);
    assert!(!in_graphics_driver(&t));
    assert!(!in_graphics_driver(""));
}
