# Troubleshooting

## Windows or macOS blocks Kova

Kova has no paid certificate, so both systems warn you the first time. Follow the steps for [Windows](install.md#windows) or [macOS](install.md#macos).

## I can't read older messages

This device doesn't have their keys yet. Open **Settings**, **Encryption** and unlock with your recovery key, or verify with another device. [More about encryption](encryption.md).

If it says that the message was sent before you joined, you can't read it.

## No notifications on Android

Open **Settings**, **Notifications** in Kova. It tells you what is wrong:

- **Blocked by your phone:** allow notifications for Kova.
- **Google's push service doesn't answer:** without Google Play services, messages and calls only arrive while Kova is open.
- **This build has no push service:** you use a build without push. [Install the normal one](install.md#android).

If all of this is fine, turn off battery saving for Kova in the settings of your phone.

## A call doesn't start

- **Your homeserver has no call server:** starting a group call needs one, a LiveKit server. Ask the admin of your homeserver, or let somebody from a homeserver that has one start the call.
- **The call server doesn't let people from your homeserver in, or speak:** the admin of that call server decides who may join. Old homeservers can't join calls on other homeservers at all, Synapse can since version 1.167.
- **Members can't join calls here:** the room doesn't allow it yet. An admin can change it in the settings of the room under **Roles**.

## Nobody hears me

Check the microphone under **Settings**, **Voice and video**. On macOS and Windows, also allow Kova to use the microphone in the privacy settings of your system.

## I can't share my screen on Linux

On Wayland, Kova asks your desktop through `xdg-desktop-portal`. Install it with the backend of your desktop, and the PipeWire plugin of GStreamer: `gstreamer1.0-pipewire` on Debian and Ubuntu, `gst-plugin-pipewire` on Arch Linux.

## A video doesn't play on Linux

Install the libav plugin of GStreamer: `gstreamer1.0-libav` on Debian and Ubuntu, `gst-libav` on Arch Linux.

## My Linux laptop gets warm or loses battery

If it has two graphics chips, turn on **Use the integrated GPU only** under **Settings**, **Advanced**, and restart Kova.

## Kova doesn't start

Start it from a terminal and read what it says:

```sh
KOVA_LOG=warn kova
```

## Report a bug

1. Open **Settings**, **About** and choose **Copy all**.
2. Open a [new issue](https://github.com/KovaChat/Kova/issues/new/choose) and paste it there.

Logs can contain room and user IDs, so read them before you share them. Report security problems [in private](https://github.com/KovaChat/Kova/security/advisories/new).
