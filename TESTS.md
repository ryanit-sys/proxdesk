# ProxDesk 1.6.1 - First SSH connection

26 tests passed and 2 opt-in tests were skipped. A separate Windows OpenSSH loopback test used an isolated profile without a .ssh directory. It checked that review left the file absent, simulated approval and verified terminal data after reconnecting. A physical second PC was not tested.

# ProxDesk 1.6.0 - Direct SSH

26 tests passed, 2 opt-in tests skipped. Theme tests check neutral Dark surfaces and all three saved theme identifiers. Simulated pointer input selected all three Add options and Escape closed the menu in both regular and compact modes. A separate loopback integration run saved and reloaded an SSH entry with no clusters, connected to localhost on a custom port with a temporary key and exchanged terminal data. The fixture used isolated OpenSSH host keys and an IPv4 listener.

# ProxDesk 1.5 · Layout and updates

19 tests passed, 2 opt-in tests skipped. Release metadata tests cover numeric ordering, older versions, invalid tags and malformed SHA-256 digests.

# ProxDesk 1.4 · Settings

18 tests passed and 2 opt-in tests were skipped. A simulated egui test opened both settings pages using Ctrl+Shift+S and Ctrl+Shift+H with a tab present. Escape discarded draft edits without scheduling a layout write.

# ProxDesk 1.3 • Tab reordering

Native simulated pointer events verified moving the first tab to the end and cancelling a drop outside the tab strip. Model tests verified moves in both directions, selected session identity and retained screen contents. 17 tests passed, 2 opt-in tests skipped. A separate instrumented native build used two live SSH sessions with saved profiles and simulated pointer and keyboard events. Moving the active tab right, selecting the new first tab with Ctrl+Shift+1 and dragging the inactive tab back left preserved the selected session each time. Hostname markers matched the intended VM before and after both moves. Both test sessions exited cleanly.

# ProxDesk 1.2 • Nano regression

Tested with native UI events on guest A through saved SSH login, using the normal remote login shell. Version 1.1 reported TERM=dumb and misplaced nano controls and file text. The earlier test shell had explicitly set TERM and missed this issue.

With the new SSH launch settings the shell reported TERM=xterm-256color. GNU nano 7.2 displayed an existing four-line temporary configuration file. After inserting a comment and pressing Ctrl+O, Enter, Ctrl+X, nano reported Wrote 5 lines. The shell returned the expected five lines and 64 bytes. Reopening the file in nano confirmed the edit. No real configuration files were edited. The test variant enabled stricter host key checks and automated UI events. 15 standard Rust tests passed, two opt-in fixtures skipped.
# ProxDesk 1.1 • Live SSH validation

Two concurrent SSH sessions used existing login profiles and previously trusted host keys on guest A and guest B. The integration build used the same native UI, SSH, ConPTY and VT code with automated egui events, a temporary shell and temporary files. No passwords or API tokens are included in this report.

- Both hosts ran nano and Vim over the test passes. nano cut and restored text with Ctrl+K / Ctrl+U, saved with Ctrl+O and Enter, then exited with Ctrl+X. Vim used insert, Escape, :wq. File contents were compared on the guests.
- A drag selection was copied to the Windows clipboard and pasted into the other tab. Normal Ctrl+C / Ctrl+V and explicit Ctrl+Shift+C / Ctrl+Shift+V were exercised. Multi-line confirmation and the right-click menu were not separately verified on the live guests.
- Ctrl+A, Ctrl+K and Ctrl+Y edited a Bash command. Ctrl+C interrupted sleep. Ctrl+Shift+1 and Ctrl+Shift+2 changed tabs. Ctrl+Shift+F and Esc focused search and returned to SSH. Escape leakage was fixed and both exit commands then succeeded.
- The Windows test clipboard marker was replaced with the prior text. A follow-up SSH check found no remaining test directories. No VM configuration, profile secrets or known_hosts entries were changed.
- Native Rust tests passed. The two opt-in fixture tests were not repeated for this build. Real SSH tests used simulated GUI input events rather than physical keystrokes.
## Installer check for 1.5.1

A disposable Rust executable launched the embedded Windows PowerShell installer using the public 1.5.0 asset. The test confirmed a deliberately incorrect SHA-256 left the executable unchanged. A matching digest installed the downloaded file and preserved the original executable in the backup.

A local HTTPS fixture and synthetic egui clicks verified QEMU start, shutdown, start and force stop. No live guest power operations were performed.
