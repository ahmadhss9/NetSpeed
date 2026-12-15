# NetSpeed

NetSpeed is a native Windows taskbar network monitor. Its taskbar widget displays download and upload rates, a two-line traffic graph, and current latency. Click it to open session statistics, or drag it along the taskbar to change its position. Right-click the widget or notification-area icon for settings, adapter selection, session reset, and Exit.

## Install

Download the installer or standalone executable from [GitHub Releases](https://github.com/ahmadhss9/NetSpeed/releases/latest). The installer supports 64-bit Windows 11 and Windows 10, installs for the current user, and enables sign-in startup by default. The app runs quietly and does not need a separately installed Rust or Visual C++ runtime.

Windows Settings → Apps can remove NetSpeed, its startup registration, and its saved configuration and statistics. Close NetSpeed from the notification-area menu before uninstalling.

## Session statistics

Automatic mode follows one active physical Wi-Fi or Ethernet adapter, preferring the adapter used by the system route. Choose a specific adapter in Settings or from the tray menu. Windows interface octet counters include local traffic. NetSpeed discards the first delta after changing interfaces, reconnecting, or resuming monitoring so it cannot add counters from the wrong time window. Ping uses the Windows route to an IPv4 address or an IPv4-capable DNS hostname. Its results are independent of the selected traffic counter.

Click the widget to see the full activity graph and side-by-side download and upload statistics. In NetSpeed Settings, you can set the widget size from 50% to 150% and set each graph to show 5–120 seconds. The defaults are 15 seconds on the taskbar and 60 seconds in the flyout. Click the full graph to toggle the creator credit.

Each launch starts a new session. NetSpeed checkpoints it every 30 seconds and saves it on normal exit. **Previous session** shows the recovered or archived checkpoint. **Reset session** opens a confirmation in the flyout. **Reset now** archives the current session and clears totals, peaks, and latency statistics. **Keep session** dismisses the confirmation.

Data lives in `%LOCALAPPDATA%\NetSpeed`. Settings, widget placement, and the two session records use JSON.

## Taskbar compatibility

NetSpeed uses a native GDI layered window owned by the Explorer taskbar. It stays inside a horizontal taskbar and leaves space for the notification area. Explorer window bounds and, when needed, UI Automation identify the available area. Stored positions use a monitor identifier and a relative horizontal offset. NetSpeed hides its widget when it cannot establish safe bounds. The statistics panel remains available from the notification area.

The taskbar integration was inspired by [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor). NetSpeed uses an independent implementation.

## Build

Install Rust with the Windows MSVC target and Visual Studio Build Tools with the Windows SDK. Install [Inno Setup 6](https://jrsoftware.org/inno-setup/downloads) to build the installer.

```powershell
cargo test --locked
cargo build --locked --release --target x86_64-pc-windows-msvc
./installer/build.ps1
```

The standalone Release EXE is built under `target/x86_64-pc-windows-msvc/release`. The package script writes the installer to `dist`. See [third-party notices](THIRD-PARTY-NOTICES.txt).
