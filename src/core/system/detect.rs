//! Small environment probes shared across the app (audio quality auto-tuning,
//! Linux env var setup, etc.). Kept dependency-free and cheap so they can be
//! called at startup without measurable cost.

/// Detect VMs / containers / hypervised environments on Linux.
///
/// Returns the kind of virt detected (e.g. `"kvm"`, `"vmware"`, `"oracle"`,
/// `"microsoft"`, `"qemu"`, `"lxc"`, `"docker"`...), or `None` if running on
/// bare metal / unknown.
///
/// Strategy:
/// 1. Try `systemd-detect-virt` (reliable, available on all modern systemd distros).
/// 2. Fall back to the `hypervisor` CPU flag in `/proc/cpuinfo`.
#[cfg(target_os = "linux")]
pub fn detect_linux_virt() -> Option<String> {
    if let Ok(output) = std::process::Command::new("systemd-detect-virt").output() {
        let virt = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !virt.is_empty() && virt != "none" {
            return Some(virt);
        }
        if output.status.success() {
            // Returned "none" explicitly → bare metal.
            return None;
        }
    }
    // Fallback: parse /proc/cpuinfo.
    if let Ok(content) = std::fs::read_to_string("/proc/cpuinfo") {
        let has_hypervisor = content
            .lines()
            .any(|line| line.starts_with("flags") && line.contains("hypervisor"));
        if has_hypervisor {
            return Some("unknown".to_string());
        }
    }
    None
}

/// Cross-platform "are we running inside a VM ?" check.
///
/// On Linux uses [`detect_linux_virt`]. On Windows/macOS we currently return
/// `false` since RustMusic users on those platforms typically have enough
/// dedicated resources, and the auto-detection methods are more fragile
/// (would need WMI on Windows, hard to make reliable).
pub fn is_virtualized() -> bool {
    #[cfg(target_os = "linux")]
    {
        return detect_linux_virt().is_some();
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Number of logical CPU cores available to the process.
pub fn logical_cpu_count() -> usize {
    num_cpus::get()
}

/// Pilote du GPU qui dessine (nœud `renderD*`), par exemple `amdgpu`, `i915`,
/// `vmwgfx`. `None` quand aucun nœud de rendu n'existe : pas d'accélération.
#[cfg(target_os = "linux")]
pub fn render_node_driver() -> Option<String> {
    let mut nodes: Vec<_> = std::fs::read_dir("/sys/class/drm")
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("renderD"))
        .map(|e| e.path())
        .collect();
    nodes.sort();
    nodes.into_iter().find_map(|n| {
        let driver = std::fs::read_link(n.join("device/driver")).ok()?;
        Some(driver.file_name()?.to_string_lossy().into_owned())
    })
}

/// GPU virtuels : trop lents pour les effets (flous, fondus).
#[cfg(target_os = "linux")]
const VIRTUAL_DRIVERS: &[&str] = &[
    "vmwgfx", "virtio_gpu", "virtio-gpu", "vboxvideo", "qxl", "bochs", "bochs-drm",
    "cirrus", "cirrus-qemu", "hyperv_drm",
];

/// Pilotes de cartes anciennes (Radeon d'avant 2012) : même limite.
#[cfg(target_os = "linux")]
const LEGACY_DRIVERS: &[&str] = &["radeon"];

/// GPU virtuel, ancien ou absent, ou `None` pour un vrai GPU correctement piloté.
#[cfg(target_os = "linux")]
pub fn weak_gpu() -> Option<String> {
    match render_node_driver() {
        None => Some("no accelerated GPU".into()),
        Some(p) if VIRTUAL_DRIVERS.contains(&p.as_str()) => Some(format!("virtual GPU ({p})")),
        Some(p) if LEGACY_DRIVERS.contains(&p.as_str()) => Some(format!("legacy GPU driver ({p})")),
        Some(_) => None,
    }
}

/// Mémoire vive totale en Mio (Linux), `None` si illisible ou ailleurs.
#[cfg(not(target_os = "linux"))]
fn total_ram_mib() -> Option<u64> {
    None
}

#[cfg(target_os = "linux")]
fn total_ram_mib() -> Option<u64> {
    let content = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = content.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kio: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kio / 1024)
}

/// Machine modeste : 2 cœurs logiques ou moins, ou 4 Gio de mémoire ou moins.
/// Les flous et fondus y coûtent plus qu'ils n'apportent.
pub fn modest_hardware() -> Option<String> {
    let cores = logical_cpu_count();
    if cores <= 2 {
        return Some(format!("{cores} CPU cores"));
    }
    if let Some(mio) = total_ram_mib() {
        // Marge : une machine de 4 Gio en annonce un peu moins.
        if mio <= 4 * 1024 {
            return Some(format!("{} MiB RAM", mio));
        }
    }
    None
}
