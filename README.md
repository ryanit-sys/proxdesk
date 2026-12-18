# ProxDesk 1.6.0 • Native Windows desktop

[Website](https://ryanit-sys.github.io/proxdesk/) · [Download for Windows x64](https://github.com/ryanit-sys/proxdesk/releases/download/v1.6.0/ProxDesk-1.6.exe) · [Release notes](https://github.com/ryanit-sys/proxdesk/releases) · [Rate ProxDesk](https://ryanit-sys.github.io/proxdesk/#rate)

ProxDesk is open source under the [MIT License](LICENSE). Third-party components retain their [respective licenses](THIRD-PARTY-NOTICES.txt).

Run ProxDesk.exe on Windows x64 with OpenGL support, Windows OpenSSH Client, ConPTY and curl.exe. The desktop UI uses Rust, eframe/egui and the vt100 terminal parser. No Edge, browser, WebView, HTML or local HTTP server is used. Proxmox API requests still use HTTPS. The app uses Windows fonts and a bundled icon.

## Standalone SSH

Select **Add → SSH connection** beside the search field. If the sidebar is collapsed, open **+** on the toolbar and choose **SSH connection**. No Proxmox cluster is required. Enter a hostname or IP address, an optional display name, a username and port. Use a private key, a saved login profile or enter the password at the terminal prompt. Check the host fingerprint before accepting it.

**Save only** creates a sidebar entry without connecting. **Connect** opens a tab. Clear **Save connection in the sidebar** for a one-time session. Search by connection name, host or username. Double-click to reconnect, or use the three dots to edit or remove a connection. Connection metadata is stored in connections.json beside profiles.json. Passwords remain in the protected login profiles.

## First use

Existing clusters, profiles and display preferences are read from %LOCALAPPDATA%\PveDesk. Use one app version at a time when changing settings. Never share that folder. Windows DPAPI protects API tokens and stored passwords. Addresses, usernames and key paths are visible to the local user.

1. Select **Add → Proxmox cluster** to register an endpoint with a DNS name or IPv4 address, HTTPS port, API token ID, secret and default SSH user. Use the cluster menu to manage TLS or remove the local entry. Prefer trusted certificates or a verified CA PEM. Skipping verification risks token interception. Use VM.Audit on the intended guests and the appropriate read permissions for the node and guest APIs.
2. Open **Settings → Login profiles** or **Add → Login profile** to create, update or remove a login. The terminal icon beside a node and the three dots beside a running guest open SSH settings. Choose a profile and remember the target. Double-click the name to connect with its saved profile. For QEMU, a conflicting static Cloud-Init address or a failed config check opens the connection form for review. Review addresses after DHCP changes, VMID reuse or a rebuild.
3. Node discovery prioritizes management interfaces. QEMU uses Cloud-Init addresses and ciuser, with Guest Agent fallback. LXC uses its network interfaces. Enter an address manually when needed.
4. Automatic login uses OpenSSH public key authentication and a Windows SSH_ASKPASS helper for the saved password. Disable automatic login for keyboard-interactive login, MFA or manual key passphrase prompts. Verify new host fingerprints before trusting them.
5. After a host key change, compare the displayed fingerprint with an independent console. On Linux use ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub for an Ed25519 key. Trust & Reconnect checks the fingerprint again, backs up known_hosts and replaces the entry for that address and port. Shared/wildcard entries need manual review. The feature assumes the default user known_hosts file and direct SSH.
6. Toggle the sidebar and theme from the toolbar. Drag the sidebar divider. Use the footer to change the font or reset layout. Drag the tab title left or right to the insertion line. Release outside the strip or press Escape to cancel. The active session stays selected and numbered shortcuts follow the new order. Close a tab with its close icon or middle-click. Closing the app disconnects sessions.

## Settings

Click the gear in the top toolbar or press Ctrl+Shift+S. In Appearance, choose Dark (default charcoal), Navy (original blue) or Light, set sidebar visibility and width, and preview the terminal font size. Select Save changes to apply. Restore defaults resets the draft. Cancel or Esc discards edits.

Press Ctrl+Shift+H to open Keyboard shortcuts. See [the shortcut table](SHORTCUTS.md) for mouse actions and nano commands.

## VM power controls

For a QEMU VM, use the play icon to start a stopped guest or the power icon to shut down a running guest. Review the cluster, node, VMID and name before confirming. Force stop immediately cuts power and may cause data loss. A failed shutdown never triggers a force stop automatically.

Power actions require VM.PowerMgmt on the intended VM in addition to inventory read access. Keep permissions scoped to the guests you manage. ProxDesk waits for the Proxmox task and verifies the resulting guest state. Check the status bar for errors and the Proxmox task log before retrying an unconfirmed operation.

## Updates

Settings → Updates controls startup checks and installation on exit. This is enabled by default. ProxDesk checks the GitHub Releases API using the repository ID over verified HTTPS. The cluster TLS settings never apply to updates. To check manually, select Check for updates. If automatic updates are off, use Install once on exit for a single update.

After a newer stable release is detected, closing the app starts a hidden Windows PowerShell helper. It downloads ProxDesk.exe, checks SHA-256 against the GitHub asset digest, then replaces the executable and saves the previous file as a .bak beside it. Keep the executable in a writable folder and allow the download to finish before reopening. The update trusts the GitHub release publisher. There is no separate code signature. If the update fails, check %LOCALAPPDATA%\PveDesk\update-error.txt or download the release manually.

## Keyboard

Ctrl+Shift+F opens search. Esc returns to the terminal. Ctrl+Shift+1 through 9 switch tabs. Drag to select text. Ctrl+C copies a selection and clears it. With no selection Ctrl+C interrupts the running command. Ctrl+V pastes at a normal shell prompt. In alternate-screen editors such as nano and Vim it retains its editor function. Ctrl+Shift+C and Ctrl+Shift+V explicitly copy and paste. Right-click the terminal for a clipboard menu. In Vim, enter Insert mode before pasting. Multiline pastes ask for confirmation. Ctrl+K, Ctrl+U and Ctrl+O go to the terminal. Use the wheel for scrollback. The terminal supports common VT sequences, colors and alternate screen. Advanced graphics protocols, remote mouse reporting and detachable tabs are not implemented.

## Build

Use Rust stable on Windows x64 and the Windows build tools. For GNU Rust, provide MinGW binutils including dlltool and as on PATH. Run cargo test --locked --release, cargo build --locked --release, then run the included EmbedIcon.ps1 from PowerShell and copy target/release/proxdesk.exe to ProxDesk.exe. For opt-in checks see TESTS.md.

## Open-source references

- https://github.com/wezterm/wezterm — terminal workspace and session navigation
- https://github.com/alacritty/alacritty — keyboard-first terminal interaction
- https://github.com/emilk/egui — Rust desktop GUI library used by this application
- https://github.com/doy/vt100-rust — terminal parser



## Full-screen editors

Open a new SSH session. The client requests a PTY and sets TERM=xterm-256color before launching ssh.exe. An existing connection made with an older version keeps its original environment. In nano, use Ctrl+O, Enter to write, then Ctrl+X to exit. Check write permissions and the path if nano reports an error.

