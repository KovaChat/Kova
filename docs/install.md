# Install

Each button downloads the newest version of the kind you pick here. All files, also of older versions, are on the [release page](https://github.com/KovaChat/Kova/releases).

<div class="kova-platforms">
<div data-channels role="radiogroup" aria-label="Which Kova do you want?"></div>
</div>

## Windows

[Download for Windows](https://github.com/KovaChat/Kova/releases){ .md-button .md-button--primary data-asset="-win-Setup.exe" }

1. Open the downloaded `KovaApp-win-Setup.exe`.
2. If Windows says that it protected your PC, choose **More info**, then **Run anyway**. Kova has no paid certificate, so Windows doesn't know it.

Kova keeps itself up to date. You need a 64-bit Windows 10 or 11.

To remove Kova, uninstall it in the Windows settings under Apps.

## macOS

[Download for macOS](https://github.com/KovaChat/Kova/releases){ .md-button .md-button--primary data-asset="-macos-arm64.dmg" }

1. Open the downloaded file and drag Kova to **Applications**.
2. Open Kova. macOS blocks it the first time, because Kova has no paid certificate. Close the message.
3. Open **System Settings**, **Privacy & Security**, scroll down and choose **Open Anyway** next to Kova.

You need macOS 13 or newer and a Mac with an Apple chip (M1 or newer). On a Mac with an Intel chip, [build it yourself](build.md#macos).

To update, download the new version and replace the old one. To remove Kova, move it from Applications to the trash.

## Linux

Run this in a terminal:

```sh
curl -fsSL https://kova.alessiodam.dev/install.sh | sh
```

It first asks which Kova you want: **Stable** with finished versions, **Release candidate** to try almost finished versions early, or **Development** with every change as soon as it is made. Press Enter for Stable. To skip the question, end the command with `sh -s -- rc`, or with `stable` or `dev`.

It installs the newest version for your distribution and asks for your password to do so. On Arch Linux it adds the pacman repository of Kova once there is a stable version. Run it again to update. You can [read the script](https://github.com/KovaChat/Kova/blob/main/docs/install.sh) first.

The ready-made versions need a 64-bit Intel or AMD processor (x86_64) and glibc 2.39 or newer. On other systems, the script offers to build Kova from source if the [tools for that](build.md#linux) are there.

You can also install Kova by hand:

### Ubuntu and Debian

Works on Ubuntu 24.04, Debian 13 and newer, and on systems based on them, like Linux Mint 22 and Pop!_OS 24.04.

[Download the .deb](https://github.com/KovaChat/Kova/releases){ .md-button .md-button--primary data-asset="_amd64.deb" }

Install it from the folder you downloaded it to:

```sh
sudo apt install ./kova_*_amd64.deb
```

To update, download and install the new version the same way. To remove Kova, run `sudo apt remove kova`.

### Arch Linux

Kova has its own pacman repository, so it updates with the rest of your system. Import its key once:

```sh
curl -fsSL https://raw.githubusercontent.com/KovaChat/Kova/main/packaging/linux/arch/kova.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key 2A0404C6C0F3C03452DAFF58F141F31E38C35B6C
```

Add this to the end of `/etc/pacman.conf`:

```ini
[kova]
Server = https://github.com/KovaChat/Kova/releases/latest/download
```

Then install it:

```sh
sudo pacman -Syu kova
```

!!! note "Prereleases"

    The repository only has stable versions and starts with 1.0.0. Until then, or to try a prerelease, download the package and install it with `sudo pacman -U ./kova-*.pkg.tar.zst`.

    [Download the package](https://github.com/KovaChat/Kova/releases){ .md-button data-asset="-x86_64.pkg.tar.zst" }

### Other Linux

[Download the .tar.gz](https://github.com/KovaChat/Kova/releases){ .md-button .md-button--primary data-asset="-linux-x86_64.tar.gz" }

You need glibc 2.39 or newer, and GStreamer with its base, good and bad plugins. On Fedora:

```sh
sudo dnf install gstreamer1-plugins-base gstreamer1-plugins-good gstreamer1-plugins-bad-free libxkbcommon-x11
```

Then unpack Kova into `/usr/local`, from the folder you downloaded it to:

```sh
sudo tar -xzf kova-*-linux-x86_64.tar.gz -C /usr/local --strip-components=1 --no-same-owner
```

Kova is now in your app menu. To update, do the same with the new version. To remove it:

```sh
sudo rm -r /usr/local/bin/kova /usr/local/share/doc/kova \
  /usr/local/share/applications/kova.desktop \
  /usr/local/share/icons/hicolor/scalable/apps/kova.svg
```

### Good to have

- **A keyring**, like GNOME Keyring or KWallet, keeps your login safe. Without one, set an [app password](encryption.md#app-password).
- **Screen sharing on Wayland** needs PipeWire, its GStreamer plugin, and `xdg-desktop-portal` with the backend of your desktop.
- **More video formats** play with the libav plugin of GStreamer.

## Android

[Download for Android](https://github.com/KovaChat/Kova/releases){ .md-button .md-button--primary data-asset="-android-arm64.apk" }

1. Open this page on your phone and download the file.
2. Open it. If Android asks, allow your browser to install apps.
3. Choose **Install**.

You need Android 10 or newer on a 64-bit ARM phone, which is nearly every phone of the last years. Kova is not on Google Play.

Kova tells you when there is a new version. Download it and install it over the old one, your account and settings stay.

## iPhone and iPad

There is no ready-made Kova for iOS yet. Apple only lets you install apps from the App Store, TestFlight or a build signed with your own Apple ID.

- **Want Kova on TestFlight or in the App Store?** [Vote in this discussion](https://github.com/KovaChat/Kova/discussions/2). If enough people want it, it will come.
- **Can't wait?** [Build and sign Kova yourself](build.md#ios). With a free Apple ID you have to install it again every 7 days.

Until then, you can use your account on your iPhone with another [Matrix app](https://matrix.org/ecosystem/clients/).

## Check a download

Every file is built on GitHub from the public source and has a signed record of that. With the [GitHub CLI](https://cli.github.com) you can check it:

```sh
gh attestation verify <file> --repo KovaChat/Kova
```

## Next step

[Log in and send your first message](start.md).
