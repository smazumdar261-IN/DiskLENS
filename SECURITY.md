# Security Policy

DiskLENS is designed to operate strictly on the user's local workstation. As a system and disk inspection utility that can touch filesystems and run diagnostic probes, security and responsible privilege handling are paramount.

---

## 1. Local-Only Execution Boundary

- **Zero Telemetry / No Network Phone-Home**: DiskLENS does not transmit scan metadata, folder structures, filenames, SMART diagnostics, or system metrics over the network.
- **Outbound Links**: Outbound HTTP/HTTPS actions occur exclusively via the operating system's default browser handler when explicitly initiated by the user (such as opening repository links or changelogs).
- **Subprocess Execution**: Helper tools (`lsblk`, `smartctl`, `pkexec`) are probed read-only via standard OS binaries with restricted arguments.
- **Trash & Deletion Safeguards**: File removals use system trash mechanisms (`trash-cli` / FreeDesktop trash specs) with confirmation dialogs and do not perform blind recursive destructive deletions.

---

## 2. Supported Versions

Security updates and patches are provided for the following releases:

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x   | :white_check_mark: |
| < 0.1.0 | :x:                |

---

## 3. Reporting a Vulnerability

If you discover a potential security vulnerability within DiskLENS (for example, privilege escalation vectors, path traversal vulnerabilities, or unsafe IPC / command execution), please report it responsibly:

1. **Private Disclosure**: Do **not** open a public GitHub issue.
2. **Contact**: Open a private [GitHub Security Advisory](https://github.com/smazumdar261-IN/DiskLENS/security/advisories/new).
3. **Include Details**:
   - Detailed description of the vulnerability.
   - Proof-of-concept steps or reproduction environment (OS distribution, kernel version, privileges).
   - Potential impact on user data or system integrity.

### Response Timeline
- **Initial Acknowledgement**: Within 48 hours.
- **Status Assessment & Triage**: Within 5 business days.
- **Patch Release & Advisory Publication**: Coordinated with the reporter prior to public announcement.

Thank you for helping keep DiskLENS and its users secure!
