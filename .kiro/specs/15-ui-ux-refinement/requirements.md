# Requirements Document
## Introduction
S15 is a UI and UX refinement of the shared packages and modules, found by using the S14 builds against a real server. The pages live in shared code, so Doctor, Deploy and every generated app improve together. These requirements are derived from `design.md`.
## Requirements
### Requirement 1: Pick an SSH key when adding a server
1. The server form SHALL list the private key files found in the user's `~/.ssh` directory and let the user select one.
2. The user SHALL still be able to type any path ("Other path…"). Editing a server whose key is not in the list SHALL show that path.
3. Detection SHALL be a typed shared command with no input. It SHALL return only the path, file name and a key type guess for files whose first line is a private key header. It SHALL never return, log or send key contents, and SHALL never read outside `~/.ssh`.
4. The command SHALL be added to the shared command list, so Doctor, Deploy and the starter get it, and every drift test, `build.rs` list and capability file SHALL include it. It SHALL be read-only and need no feature flag.
### Requirement 2: Overview
1. The Overview SHALL show the server identity (host name, operating system, kernel, architecture) above the metrics.
2. Uptime, CPU, memory and the root filesystem SHALL be tiles with an icon and, for CPU, memory and disk, a usage bar. The bar colour SHALL follow thresholds (normal, 75% warning, 90% critical) and SHALL never be the only signal: the value is always shown as text.
3. Filesystems SHALL show a usage bar in the table.
4. Every value that was shown before SHALL still be shown.
### Requirement 3: Monitoring
1. Monitoring SHALL open with a plain-language health summary of the newest sample ("Everything looks normal", or the list of what needs attention, each with its value and why it matters).
2. The summary SHALL be computed from documented thresholds in a pure, unit-tested function. It SHALL say "not enough data" instead of guessing when a value is missing.
3. Metrics SHALL be grouped: Processor and memory (CPU, load, memory, swap) with usage bars; Disk and network (read, write, receive, transmit) with direction icons.
4. Charts SHALL sit in titled panels, show the current value in the title row, and keep the hover and keyboard readout.
5. Controls, sample counts, skipped-sample notices and limitations SHALL stay, and SHALL be quieter than the data.
### Requirement 4: Provisioning checkboxes
1. Checkboxes SHALL look and align the same in light and dark themes: a token-coloured box with a visible check mark and focus ring.
2. In the Software table the checkbox SHALL align with the first line of its component name.
### Requirement 5: Terminal
1. The terminal SHALL sit in a framed panel with a header showing the session state, `user@host`, and the actions (copy, paste, full screen).
2. The terminal SHALL use a complete 16-colour palette tuned for light and for dark, a comfortable line height and padding, and a bar cursor.
3. The safety notice that commands run unreviewed SHALL stay visible, and SHALL be shown as one compact line.
4. Keyboard, paste, clipboard and full-screen behaviour SHALL NOT change.
### Requirement 6: Unchanged guarantees
1. No page SHALL lose a disclosure, a state (loading, empty, disconnected, error) or a keyboard path.
2. Doctor SHALL stay read-only. The only new command is the shared key list in Requirement 1.
3. Light, dark and system themes SHALL meet the documented contrast pairs. No dependency SHALL be added.
4. `freezePrototype` SHALL stay on for every app.
### Requirement 7: Verification and release builds
1. Unit tests SHALL cover the key detection, the health thresholds and the bar thresholds. Drift tests SHALL pass.
2. All required checks SHALL pass, then the old release bundles SHALL be removed and Doctor, Deploy and the generated app SHALL be rebuilt in release mode and opened.
3. `docs/design-system.md` and the user guide SHALL describe the new components and the key picker.
