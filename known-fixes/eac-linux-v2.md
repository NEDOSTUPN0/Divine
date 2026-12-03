# Easy Anti-Cheat for Linux

Fortnite (and, later, other games) runs Easy Anti-Cheat for Linux, also called
EAC v2. Unlike the old EAC runtime it has no kernel driver of its own. Instead,
before the game starts it checks that your machine booted in a way that can be
trusted, and refuses to start the game when it did not.

That makes the setup a matter of firmware and boot loader, not of Proton or
Divine. How much work it is depends mostly on your distribution: on some it is
a few switches, on others it means booting a kernel your distribution did not
build.

Divine checks everything that can be checked from userspace and lists it on the
game's page, under Known Fixes. Start there to see what your machine still
lacks.

> **Stuck?** Hand this file to your AI agent (Claude Code, Codex, or whatever
> you use) together with the name of your distribution and the output of the
> commands under [Checking it yourself](#checking-it-yourself). It has
> everything needed to walk you through the rest.

## What EAC checks

| Requirement | What it means | Usual fix |
| --- | --- | --- |
| Secure Boot | The firmware verifies the boot loader and kernel | Turn it on in the firmware settings |
| Trusted keys | Boot loader, kernel and **every** kernel module are signed by a key Epic recognises | Use your distribution's signed kernel, or CachyOS's EAC kernel |
| TPM 2.0, measured boot | The boot chain is recorded in the TPM | Turn on fTPM (AMD) or PTT (Intel) |
| A suitable boot manager | It verifies what it loads against Secure Boot and measures it into the TPM, and is itself signed with a trusted key | systemd-boot, or GRUB signed by your distribution through shim; Limine does not measure |
| Kernel lockdown | `lockdown=integrity`, set explicitly at boot | Kernel parameter, even where the kernel locks itself down under Secure Boot |
| BPF LSM | `bpf` in the list of security modules | Kernel parameter `lsm=...,bpf` |
| Signed modules only | `module.sig_enforce=1` | Kernel parameter |
| kexec disabled | `kernel.kexec_load_disabled=1` | Kernel parameter `sysctl.kernel.kexec_load_disabled=1` |
| IOMMU without passthrough | `iommu.passthrough=0` and `intel_iommu=on` on the command line (not required on handhelds) | Firmware setting plus kernel parameters |
| EAC service | A small systemd service the game talks to | Installed by the game on its first start |

Two things catch people out:

- **EAC looks for the text `intel_iommu=on` on the kernel command line even on
  AMD processors.** The kernel ignores it there, but the game will not start
  without it. Remove `iommu=pt` too, if you have it for virtual machines.
- **Your own keys belong in `db`, never in MOK.** Your own Secure Boot keys
  are fine for other boot entries, as long as the entry you play from is
  verified by a key Epic knows. Machine Owner Keys are different: the kernel
  trusts every enrolled MOK for modules, so EAC requires **all** of them to be
  well known, whether anything signed with them is loaded or not. A MOK you
  once enrolled for DKMS or akmods, which is how the NVIDIA driver is usually
  signed on Fedora and Ubuntu, fails the check on its own. List them with
  `mokutil --list-enrolled` and remove your own with `mokutil --delete`.
- **Never re-sign the trusted files with your own key.** A kernel or boot
  manager that already carries your distribution's or CachyOS's signature must
  not be run through `sbctl sign`, even when `sbctl verify` lists it as
  unsigned. A second signature makes the boot count as verified by your key.
- **Lockdown and kexec must be set explicitly at boot.** Some kernels lock
  themselves down under Secure Boot anyway, but Epic asks for
  `lockdown=integrity` and the kexec switch on the command line.

You do not have to run like this all the time. Epic explicitly allows a
separate boot entry with the required kernel and command line that you pick
only when you play; the requirements are checked when a protected game starts.
Starting the game on a machine that does not meet them only shows an error,
it does not get you banned.

Steam Deck and other SteamOS machines are not supported for now: Epic says they
lack the Secure Boot support it needs. Do not enrol Secure Boot keys on a Steam
Deck: it has no standard way to turn Secure Boot off again, and can end up
unable to boot. Tournaments are not available on Linux
yet either.

## General steps

1. **Firmware settings.** Boot in UEFI mode with CSM off. Turn on the TPM
   (fTPM / PTT), the IOMMU (AMD-Vi or SVM on AMD, VT-d on Intel) and Secure
   Boot. Changing Secure Boot keys changes what the TPM measures: if you dual
   boot Windows with BitLocker, or bound a LUKS disk to the TPM, have the
   recovery key or passphrase at hand first.
2. **A trusted boot chain.** Use your distribution's signed kernel and boot
   loader, or CachyOS's EAC kernel (see below). A kernel you built yourself will
   not pass.
3. **Kernel parameters.** Add what your distribution does not already set:

   ```
   lockdown=integrity module.sig_enforce=1 iommu.passthrough=0 intel_iommu=on sysctl.kernel.kexec_load_disabled=1
   ```

   and `bpf` at the end of the `lsm=` list. Read your current list with
   `cat /sys/kernel/security/lsm` and append `,bpf` to it, for example
   `lsm=landlock,lockdown,yama,integrity,apparmor,bpf`.
4. **Kernel modules.** Every module must carry a trusted signature. For NVIDIA,
   use a driver package your distribution signs, not one built by DKMS or
   akmods on your machine, and remove any MOK of your own (see above).
5. **Reboot and check** with Divine or the commands below.
6. **Start the game.** On its first start EAC asks to install its service and
   then asks for your password. Answer yes.

In Divine itself there is nothing to set: the old EasyAntiCheat Runtime is
switched off for these games automatically, since EAC v2 does not use it. Any
GE-Proton or Proton-CachyOS build works; the official launcher uses GE-Proton.

## Distributions

Epic tested Fortnite on Bazzite, CachyOS, Fedora, Omarchy and Ubuntu, with
feedback from Nobara's maintainers as well. Its announcement of EAC v2 lists the
keys it treats as well known, for Secure Boot `db` and for MOKs:

- Canonical Ltd. Master Certificate Authority (Ubuntu, Linux Mint and others)
- Fedora Secure Boot CA (Fedora, Silverblue and others)
- Universal Blue (Bazzite, Bluefin, Aurora)
- Debian Secure Boot CA (Debian and derivatives)
- openSUSE Secure Boot CA, SUSE Linux Enterprise Secure Boot CA
- Rocky Linux Secure Boot Root CA, AlmaLinux Secure Boot CA
- Microsoft UEFI CA, which signs shim

CachyOS's EAC CA is not on that list but is accepted: CachyOS's EAC kernel is
signed with it, and Fortnite runs on it. Epic plans to grow the list and to
publish it as open source. A distribution whose kernel is signed with one of
these has the hardest part done already. Only
the NixOS section was walked through end to end for this page, and CachyOS has
its own guide; the rest
follows from what EAC checks and how each distribution signs its kernel and
drivers, so treat it as a starting point and check the result with Divine.

### CachyOS

The easiest one. CachyOS ships a kernel built and signed for EAC
(`linux-cachyos-eac`), a systemd-boot signed with the same key, signed NVIDIA,
ZFS and r8125 modules for that kernel, and a script that sets it all up. Your
own Secure Boot keys stay; the CachyOS EAC CA is added next to them, and the
EAC kernel gets its own boot entry.

1. Update the system (`sudo pacman -Syu`); the script needs cachyos-settings
   1.4.4 or newer.
2. Unless you already use Secure Boot with keys made by sbctl, put the
   firmware into Setup Mode with Secure Boot off
   (`systemctl reboot --firmware-setup`).
3. Run `sudo eac-setup`. It enrols the keys, installs the packages that match
   your hardware, signs your normal kernels and boot manager with your own key,
   and creates the EAC entry from your current kernel options.
4. Turn Secure Boot on in the firmware.
5. Run `sudo eac-setup boot` to boot into the EAC entry once, then check it
   with `sudo eac-status`. The next reboot is your normal system again.

With Limine, rEFInd or GRUB as boot manager, the script installs the signed
systemd-boot as a separate firmware entry and boots it with BootNext; never
start the EAC kernel from your usual boot menu, it will not pass. GRUB support
is experimental and does not work with an encrypted /boot yet. DKMS modules,
such as `virtualbox-host-dkms`, do not load in the EAC entry.

The full guide, including the manual steps:
<https://wiki.cachyos.org/configuration/easy_anti_cheat/>

### Fedora

Fedora's kernel and boot loader are signed through shim with Microsoft's key,
so Secure Boot works with the firmware's factory keys and nothing needs to be
enrolled. Add the missing kernel parameters with `grubby`:

```sh
sudo grubby --update-kernel=ALL --args="lockdown=integrity iommu.passthrough=0 intel_iommu=on module.sig_enforce=1 sysctl.kernel.kexec_load_disabled=1"
```

`lockdown=integrity` is there even though Fedora's kernel locks itself down
under Secure Boot, because Epic wants it set explicitly. Add `lsm=...,bpf` the
same way if `bpf` is missing from `/sys/kernel/security/lsm`.

The NVIDIA driver from RPM Fusion is built by akmods and signed with a MOK
generated on your machine, which EAC does not accept, and the enrolled MOK
alone is enough to fail the check. Until there is a signed NVIDIA package for
Fedora, NVIDIA users are better served by Bazzite or CachyOS.

### Bazzite

Tested by Epic, and its kernel is signed with the Universal Blue key Epic
recognises. Bazzite 45 and later ship a checker for exactly this:

```sh
ujust check-anticheat
```

It compares the machine against EAC's requirements and says what to change.
There is no separate guide for Fortnite. Secure Boot itself needs Bazzite's key
enrolled first, or the machine will not boot once it is on: with Secure Boot
still off, run `ujust enroll-secure-boot-key`, reboot, confirm the key in the
blue MokManager screen (the password is `universalblue`), then turn Secure
Boot on. Bazzite's guide:
<https://docs.bazzite.gg/General/Installation_Guide/secure_boot/>

### Ubuntu

Ubuntu's kernel is signed through shim like Fedora's. It locks itself down
under Secure Boot, but add `lockdown=integrity` explicitly anyway. Install the
NVIDIA driver with `ubuntu-drivers`, which picks the prebuilt modules Canonical
signs; a driver that falls back to DKMS is signed with your own MOK, and that
MOK fails the check. The same goes for Linux Mint.

Add the kernel parameters in `/etc/default/grub` to
`GRUB_CMDLINE_LINUX_DEFAULT`, then run `sudo update-grub`. Ubuntu's default LSM
list does not include `bpf`, so add the whole list with it, for example
`lsm=landlock,lockdown,yama,integrity,apparmor,bpf`.

### Omarchy

Tested by Epic. Omarchy 4.6 was announced to bring a signed systemd-boot and
kernel for Secure Boot, made for exactly this, but at the time of writing it
was not released and there is no published guide. Until then, the general
steps above and the checks in Divine are what there is.

### Debian and openSUSE

Not tested by Epic, but their kernels are signed through shim with keys on
Epic's list, so the general steps should apply as they do for Fedora and
Ubuntu: Secure Boot on, kernel parameters added, and no modules signed with
your own MOK.

### Arch Linux and others without a signed kernel

Arch's kernel is not signed with a key Epic knows, and a kernel you sign
yourself does not pass. The way out is the one CachyOS uses: CachyOS's EAC
kernel and signed systemd-boot from the CachyOS repository, as an extra boot
entry. If your boot manager is Limine, rEFInd or a GRUB you signed yourself,
add the signed systemd-boot as its own firmware entry, the way the CachyOS
guide's manual steps describe. Untested on plain Arch.

### NixOS

NixOS does not sign its boot chain with a recognised key, and the game cannot
install its own service there. It does work, though. This is how it was done
on one machine (AMD, NVIDIA, Gigabyte board), as a NixOS module that can be
switched off again:

1. **Kernel.** chaotic-nyx packages CachyOS's prebuilt, signed EAC kernel and
   its signed NVIDIA open modules without touching the signatures
   (`pkgs/linux-cachyos-bin`, `linuxPackages_cachyos-eac-bin`). It is added as
   a `specialisation`, so the usual kernel stays the default boot entry and
   the EAC one is picked from the boot menu. Inside the specialisation:
   `boot.kernelPackages` set to that package set, the NVIDIA driver switched
   to the version CachyOS signed modules for (nixpkgs' `production` branch has
   to match it), out-of-tree modules dropped, and the kernel parameters above
   with `iommu=pt` filtered out.
2. **Boot loader.** CachyOS's signed systemd-boot is copied over the ESP's
   `EFI/systemd/systemd-bootx64.efi` and `EFI/BOOT/BOOTX64.EFI` in
   `boot.loader.systemd-boot.extraInstallCommands`. It boots every entry;
   without Secure Boot nothing changes.
3. **Keys.** The firmware was put into Setup Mode, then `sbctl create-keys`
   and `sbctl enroll-keys --microsoft --custom` with the CachyOS EAC CA in
   `/var/lib/sbctl/keys/custom/db/`. `db` then holds your own key, Microsoft's
   (Windows and the GPU's firmware need them) and CachyOS's. On Gigabyte
   boards, turn off **Factory Key Provision** first, or the firmware quietly
   puts its factory keys back on the next boot. Do not pass
   `--firmware-builtin`.
4. **Signing the regular kernels.** The same install hook signs every NixOS
   kernel image on the ESP with your own key, so the regular entries keep
   booting with Secure Boot on. Images already signed by CachyOS are skipped.
5. **The EAC service.** The game downloads Epic's setup binary to
   `/tmp/EasyAntiCheat_EOS_Setup.*` when it asks to install the service, and
   deletes it seconds later. Copy it while it exists, add it to the store with
   `nix store add --mode flat`, and package it with `autoPatchelfHook` against
   `systemd` (it links `libsystemd.so.0`). Then declare what the installer
   would have written: a socket `easyanticheat_eos` with
   `ListenSequentialPacket=@easyanticheat_eos`, a `Type=notify` service with
   `Environment=EAC_MODE_SERVICE=1`, and through tmpfiles
   `/usr/local/bin/easyanticheat_eos` plus
   `/var/lib/easyanticheat_eos/authorizedusers/<uid>`. Check it with
   `EasyAntiCheat_EOS_Setup verify-installation standalone --uid=<uid>`.

## Checking it yourself

```sh
bootctl status | grep -i 'secure boot'               # enabled
cat /sys/class/tpm/tpm0/tpm_version_major            # 2
cat /sys/kernel/security/lockdown                    # [integrity]
cat /sys/kernel/security/lsm                         # ...,bpf
cat /sys/module/module/parameters/sig_enforce        # Y
cat /proc/sys/kernel/kexec_load_disabled             # 1
ls /sys/kernel/iommu_groups | head -1                # not empty
cat /proc/cmdline                                    # iommu.passthrough=0 intel_iommu=on, no iommu=pt
grep -c easyanticheat_eos /proc/net/unix             # 1 once the service is installed
```

## Messages you may see

- **"Easy Anti-Cheat service installation required. Install now?"** The first
  start. Answer yes and enter your password.
- **"This game requires iommu.passthrough=0 and intel_iommu=on at boot."**
  Add both to the kernel command line, also on AMD, and reboot.
- **The game says the system is not supported although every check passes.**
  Most often the wrong boot entry was started: the EAC kernel booted from
  Limine, GRUB or an automatically created entry instead of the signed
  systemd-boot one. On MSI boards it can also be the firmware's default
  policy, which starts every file without verifying it even with Secure Boot
  on: in the Secure Boot settings set Image Execution Policy to Deny Execute
  for fixed and removable media, or Secure Boot Preset to Maximum Security.
  Do not switch Secure Boot Mode to Standard or restore factory keys there;
  both remove your keys and the CachyOS CA.
- **"Easy Anti-Cheat service installation failed with 13."** The installer
  could not run. `~/.cache/com.epicgames.easyanticheat/service.log` says why.
  On NixOS this is expected; see above.

## Links

- CachyOS wiki: <https://wiki.cachyos.org/configuration/easy_anti_cheat/>
- Easy Anti-Cheat support articles: <https://www.easy.ac/support/articles>
- Epic's announcement of EAC v2, with the requirements and the key list:
  <https://onlineservices.epicgames.com/news/introducing-easy-anti-cheat-linux-v2>
- Epic's announcement of Fortnite on Linux, which links its player guide:
  <https://onlineservices.epicgames.com/news/eac-linux-v2-brings-fortnite-to-linux-in-beta>
- Questions for Epic from distribution maintainers: linux-gaming@epicgames.com
