# Boni

**Boni** (BONI Opens Numerous Images) is a desktop image viewer and editor for Windows, Linux, and macOS.

**[Download Boni from GitHub Releases](https://github.com/szega83/boni/releases)**

| Dark mode (English) | Light mode (German) |
| --- | --- |
| ![Boni showing a mountain sunset in dark mode with English menus](docs/screenshot.png) | ![Boni showing the same mountain sunset in light mode with German menus](docs/screenshot-light-de.png) |

- Browse a folder with thumbnails, zoom, and slideshows.
- Crop, resize, rotate, adjust colours, and draw on images.
- Convert or rename a folder of images with batch processing.
- Press **F1** for in-app Help or **F11** for keyboard shortcuts.

> [!NOTE]
> Boni is Based ON Irfanview

I’ve used IrfanView for over 20 years. I missed it on Linux, so I built Boni to bring that familiar experience to my Linux desktop.

## Install

| Platform | Download and open |
| --- | --- |
| Windows x64 | Extract `Boni-<version>-windows-x64.zip` and double-click `Boni.exe`. |
| Linux x64 | Extract `Boni-<version>-linux-x64.tar.gz` and run `./boni`. To add Boni to your application menu for your user account, run `./install-linux.sh` from the extracted directory. The build targets Ubuntu 22.04 x64 with an X11 or Wayland desktop. |
| macOS | Extract `Boni-<version>-macos-universal.zip` (one download for Apple Silicon and Intel Macs). Move `Boni.app` to Applications and open it. These downloads are distributed without Apple notarization. See [Apple’s first-launch instructions](https://support.apple.com/en-us/102445) if macOS blocks the app. |

Each release includes `SHA256SUMS` to verify the downloads.

Boni is an independent app inspired by IrfanView. Boni’s project files are available under the [MIT License](LICENSE). See [CONTRIBUTING.md](CONTRIBUTING.md) to build from source or run the tests.
