# Plugin_Windows

Windows as a build target: compiler and SDK checks, self-contained game folders, code signing

`pulsar.platform_windows`: a target platform plugin for the Pulsar engine. Pulsar-Native vendors this repository at `plugins/vendor/platform_windows`; it builds only inside a Pulsar-Native checkout.

## Settings

Project Settings, **Windows**, page **App** (new behaviour is not yet verified by a run):

- **Console Window** (`Debug builds only` or `Always`): when the game opens a console window beside its own.
- **Icon**: a `.ico` file, relative to the project's folder, that Explorer and the taskbar show for the
  packaged game. Empty: no icon.

Packaging also gives the program a version resource with the game's name and version, before it is signed.
An icon that cannot be read or embedded fails the package.
