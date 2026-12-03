//! Whether this machine meets what Easy Anti-Cheat for Linux (v2) asks of it.
//!
//! EAC v2 has no kernel driver of its own. Before a protected game starts, it
//! checks that the boot was verified and measured and the kernel locked down,
//! and refuses to run otherwise. Every one of those checks reads back from /sys
//! and /proc as an ordinary user, the same on every distribution, so Divine can
//! name the one that fails before the game does. Fixing it is firmware and boot
//! loader work that differs per distribution; `known-fixes/eac-linux-v2.md`
//! covers that.
//!
//! Not checked, because userspace cannot see it: whether the kernel and its
//! modules were signed with a key Epic recognises.

use std::fs;
use std::path::Path;

/// The firmware's global SecureBoot variable: four bytes of attributes, then
/// the value.
const SECURE_BOOT_VAR: &str =
    "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
/// The service's socket, which the game connects to when it starts.
const SERVICE_SOCKET: &str = "@easyanticheat_eos";

pub struct Requirement {
    pub title: &'static str,
    pub met: bool,
    /// What to change when it is not met.
    pub hint: &'static str,
    /// The game cannot start without it. The one requirement that is not is
    /// the service, which the game installs itself on its first start.
    pub blocking: bool,
}

/// Reads the machine's state now. Small files only, cheap enough for the main
/// thread.
pub fn requirements() -> Vec<Requirement> {
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
    let cmdline = read("/proc/cmdline");

    let required = |title, met, hint| Requirement {
        title,
        met,
        hint,
        blocking: true,
    };
    vec![
        required(
            "Secure Boot",
            secure_boot_on(&fs::read(SECURE_BOOT_VAR).unwrap_or_default()),
            "Turn on Secure Boot in the firmware settings. The boot loader and \
             kernel must be signed with a key Epic recognises.",
        ),
        required(
            "TPM 2.0",
            read("/sys/class/tpm/tpm0/tpm_version_major").trim() == "2",
            "Turn on the TPM in the firmware settings (fTPM on AMD, PTT on Intel).",
        ),
        required(
            "Kernel Lockdown",
            lockdown_on(&read("/sys/kernel/security/lockdown")),
            "Boot with lockdown=integrity. Epic wants it set explicitly, even where \
             the kernel locks itself down under Secure Boot.",
        ),
        required(
            "BPF Security Module",
            lsm_has_bpf(&read("/sys/kernel/security/lsm")),
            "Add bpf to the lsm= kernel parameter.",
        ),
        required(
            "Signed Modules Only",
            read("/sys/module/module/parameters/sig_enforce").trim() == "Y",
            "Boot with module.sig_enforce=1.",
        ),
        required(
            "kexec Disabled",
            read("/proc/sys/kernel/kexec_load_disabled").trim() == "1",
            "Boot with sysctl.kernel.kexec_load_disabled=1.",
        ),
        required(
            "IOMMU",
            has_entries(Path::new("/sys/kernel/iommu_groups")),
            "Turn on the IOMMU in the firmware settings (AMD-Vi or SVM on AMD, \
             VT-d on Intel).",
        ),
        required(
            "IOMMU Kernel Parameters",
            iommu_params_ok(&cmdline),
            "Boot with iommu.passthrough=0 intel_iommu=on, and without iommu=pt. \
             EAC looks for intel_iommu=on even on AMD processors.",
        ),
        Requirement {
            title: "Easy Anti-Cheat Service",
            met: has_abstract_socket(&read("/proc/net/unix"), SERVICE_SOCKET),
            hint: "The game installs it on its first start and asks for your \
                   password to do so.",
            blocking: false,
        },
    ]
}

fn secure_boot_on(var: &[u8]) -> bool {
    var.get(4) == Some(&1)
}

/// The active mode is the bracketed one. Epic asks for integrity by name, so
/// confidentiality, although stricter, is not taken for it.
fn lockdown_on(text: &str) -> bool {
    text.contains("[integrity]")
}

fn lsm_has_bpf(text: &str) -> bool {
    text.trim().split(',').any(|lsm| lsm == "bpf")
}

/// EAC reads the parameters themselves, not the IOMMU state they lead to.
fn iommu_params_ok(cmdline: &str) -> bool {
    let params: Vec<&str> = cmdline.split_whitespace().collect();
    params.contains(&"iommu.passthrough=0")
        && params.contains(&"intel_iommu=on")
        && !params.contains(&"iommu=pt")
}

fn has_abstract_socket(proc_net_unix: &str, name: &str) -> bool {
    proc_net_unix
        .lines()
        .any(|line| line.split_whitespace().last() == Some(name))
}

fn has_entries(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_boot_is_the_byte_after_the_attributes() {
        assert!(secure_boot_on(&[6, 0, 0, 0, 1]));
        assert!(!secure_boot_on(&[6, 0, 0, 0, 0]));
        assert!(!secure_boot_on(&[]));
    }

    #[test]
    fn only_integrity_counts_as_the_lockdown_mode() {
        assert!(lockdown_on("none [integrity] confidentiality\n"));
        assert!(!lockdown_on("none integrity [confidentiality]\n"));
        assert!(!lockdown_on("[none] integrity confidentiality\n"));
    }

    #[test]
    fn bpf_must_be_a_whole_entry_in_the_lsm_list() {
        assert!(lsm_has_bpf("lockdown,capability,landlock,yama,bpf\n"));
        assert!(!lsm_has_bpf("lockdown,capability,landlock,yama,apparmor\n"));
    }

    #[test]
    fn passthrough_mode_spoils_the_iommu_parameters() {
        let good = "quiet iommu.passthrough=0 intel_iommu=on amd_iommu=on";
        assert!(iommu_params_ok(good));
        assert!(!iommu_params_ok(&format!("{good} iommu=pt")));
        assert!(!iommu_params_ok("quiet iommu.passthrough=0 amd_iommu=on"));
    }

    #[test]
    fn the_service_socket_is_found_by_its_abstract_name() {
        let table = "Num       RefCount Protocol Flags    Type St Inode Path\n\
                     0000000000000000: 00000002 00000000 00010000 0005 01 41862 @easyanticheat_eos\n\
                     0000000000000000: 00000002 00000000 00010000 0001 01 23127 /run/dbus/system_bus_socket\n";
        assert!(has_abstract_socket(table, SERVICE_SOCKET));
        assert!(!has_abstract_socket(table, "@easyanticheat"));
    }
}
