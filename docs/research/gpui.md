# GPUI feasibility

Research date — 14 December 2026

## Finding

GPUI provides the controls and platform interfaces for a desktop prototype.
This review covers documentation only. No build or device test took place.
The first release targets Windows. The other rows give background information only.

The [Rust API reference](https://docs.rs/gpui/latest/gpui/) showed GPUI 0.3.0 at review time.
The project uses Apache-2.0. Its API can change before version 1.0.
The project does not guarantee a minimum Rust version.
The [installation guide](https://gpui.rs/docs/installation/) specifies stable Rust and two crates.
The `gpui` crate supplies the interface types.
The `gpui_platform` crate connects the app to the operating system.

## Platform checks

These are development requirements for candidate platforms.

| Platform guide | Build requirements | Runtime checks |
| --- | --- | --- |
| [Windows](https://gpui.rs/docs/platforms/windows/) | Use MSVC and the Windows SDK. Check for `fxc.exe` in a release build. | Check Direct3D 11 graphics and DirectWrite text. |
| [macOS](https://gpui.rs/docs/platforms/macos/) | For the default build, use full Xcode with Metal tools. Enable `font-kit`. | Check Metal graphics and text. |
| [Linux](https://gpui.rs/docs/platforms/linux/) | Install Fontconfig and the required display libraries. Enable `wayland`, `x11`, or both. | Check Vulkan or OpenGL. Test the file chooser with the desktop portal. |

## Proposed prototype

1. Build the [example window](https://gpui.rs/docs/) in debug and release modes on each approved platform.
2. Record the Rust version, crate versions, and platform features. Commit the application lockfile after a successful build.
3. Show a list of test skills. Use the [`uniform_list` example](https://gpui.rs/docs/examples/) to draw only the visible rows.
4. Assign each control a role and a label. Test keyboard focus and [screen reader output](https://gpui.rs/).
5. Scan test folders in a [background task](https://gpui.rs/docs/concepts/async/). Keep file operations out of the render function.
6. Start a second scan before the first scan ends. Verify that the first result cannot replace the second result.
7. Use [GPUI tests](https://gpui.rs/docs/concepts/testing/) to simulate selection, confirmation, and cancellation. Verify that cancellation before confirmation leaves all files intact.
8. Test the release build on a real display. Record the operating system, graphics driver, and test results.

## Failure case

GPUI [task cancellation](https://gpui.rs/docs/concepts/async/) does not reverse a file change.
Keep the file operation independent of the window.
If the window closes during an update, verify the files before the app reports success.
Test recovery with a temporary skill folder before any test with user data.
