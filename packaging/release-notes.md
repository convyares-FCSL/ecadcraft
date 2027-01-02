**A beta, for trial.** Use it on a copy of a project, and keep your own copies of what matters.

- **Your projects:** until version 1.0.0 a project made with this version may not open in a later one.
- **Windows will warn you:** these files are not signed yet. Windows may say **Windows protected your PC**. Choose **More info**, then **Run anyway**. Your browser may also ask whether to keep the file.
- **Is the file whole?** `SHA256SUMS.txt` has the checksum of every file here.

| For | Take | What it does |
| --- | --- | --- |
| Windows 10 and 11, x64 | `ecadcraft-windows-x64.msi` | Installs for you alone, with no administrator, and asks which libraries you want. A newer one replaces an older one. Your projects and settings stay when you uninstall |
| The same, without installing | `ecadcraft-windows-x64-portable.zip` | Unpack it and start `ecad-desktop.exe` |
| Debian 12, Ubuntu 22.04 or newer | `ecadcraft-linux-x86_64.deb` or `ecadcraft-linux-aarch64.deb` | Installs for everybody on the computer |
| Any Linux with glibc 2.35 or newer, as one file | `ecadcraft-linux-x86_64.AppImage` or `ecadcraft-linux-aarch64.AppImage` | Make it executable and start it; with `--install` it is in your launcher |
| The same, as a folder | `ecadcraft-linux-x86_64.tar.gz` or `ecadcraft-linux-aarch64.tar.gz` | Unpack it and start `ecadcraft`; `ecadcraft --install` adds it to your launcher |

The same files are here with the version in their names. On an Arm computer take `aarch64`.
