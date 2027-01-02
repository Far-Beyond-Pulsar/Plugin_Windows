# Windows

Build your Pulsar game for Windows. The plugin checks the compiler and SDK, makes a game folder that runs on a machine without them, sets the game's icon and version details, and signs the program.

## Getting started

1. Open your project in the Pulsar editor.
2. Open the arrow beside the build button, choose **Edit Configurations...** and select the Windows platform.
3. Build and run.
4. To change the console window or icon, open Project Settings, **Windows**.

## What you need

- [Pulsar-Native](https://github.com/Far-Beyond-Pulsar/Pulsar-Native). The plugin comes with its source (`plugins/vendor/platform_windows`), so there is nothing else to download. It is on by default. To turn it off for a project, add `"pulsar.platform_windows" = false` under `[plugins]` in the project's `Pulsar.toml`.
- The Rust toolchain.
- For MSVC targets, Visual Studio's C++ tools and the Windows SDK. The editor can install them.
- For GNU targets, a MinGW-w64 compiler on `PATH`.

## Settings

Project Settings, **Windows**, page **App** (new behaviour is not yet verified by a run):

- **Console Window** (`Debug builds only` or `Always`): when the game opens a console window beside its own.
- **Icon**: a `.ico` file, relative to the project's folder, that Explorer and the taskbar show for the
  packaged game. Empty: no icon.

Packaging also gives the program a version resource with the game's name and version, before it is signed.
An icon that cannot be read or embedded fails the package.

## For developers

`pulsar.platform_windows` is a target platform plugin. Pulsar-Native vendors this repository as a git submodule at `plugins/vendor/platform_windows`. It builds only inside a Pulsar-Native checkout.
