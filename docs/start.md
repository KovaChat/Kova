# Getting started

[Install Kova](install.md) first. Then you need a Matrix account, which takes a minute.

The first time you open Kova, it asks if it may send [anonymous problem reports](privacy.md#problem-reports). You decide, and you can change it later under **Settings**, **Privacy**. Then it asks how it should look: the zoom, compact or comfortable messages, the shape of profile pictures and the clock. All of it can be changed later under **Settings**, **Appearance**.

Then Kova asks if you are new to Matrix.

## Create an account

Choose **I'm new to Matrix**, and pick a username and password. Your account lives on [unredacted.org](https://unredacted.org), a free homeserver. It asks you to solve a captcha in your browser and to confirm your email address.

After that, Kova shows the [other chat apps](bridges.md) you can connect. You can also do that later.

To join another homeserver, like `matrix.org`, choose **I already know Matrix**, enter it and choose **Create an account** on the next page. Some homeservers don't accept new accounts or ask for a token from their admin.

## Log in

Choose **I already know Matrix**.

1. Enter your **homeserver**. That is the server your account lives on, like `matrix.org`. It is the part of your Matrix ID after the colon: `@alice:matrix.org`.
2. Kova asks the homeserver how you can log in, and shows those ways: your browser, a password, a code or a QR code.

**Already logged in on another device?** If your homeserver supports it, choose **Log in with a QR code** and scan it with Kova or Element X there. The new device is logged in and verified in one go.

## Unlock your encrypted messages

On a new device, your older encrypted messages stay locked until you prove that it is yours. Kova asks for one of these:

- your **recovery key**, or
- another device where you are logged in, to **verify** with.

Kova asks right after you log in. Until it is done, a red banner at the top of the window reminds you, because messages may look broken without the keys.

If this is your first Matrix device, open **Settings**, **Encryption** and choose **Set up recovery**. Keep the key somewhere safe. Without it and without another device, nobody can get your encrypted messages back. [More about encryption](encryption.md).

## Find people and rooms

Press ++ctrl+n++, or the **+** button on the phone, and enter one of these:

| You enter | What happens |
| --- | --- |
| `@bob:matrix.org` | Starts a direct message |
| `#matrix:matrix.org` | Joins a room or space |
| A `matrix.to` link | Opens what it points to |

To look around, choose **Explore public spaces**. It lists the public rooms and spaces of your homeserver, or of any other one you enter.

## Keep Kova running

On a computer, closing the window doesn't end Kova. It stays in the tray, so calls and notifications still reach you. Choose **Exit Kova** in the tray menu or press ++ctrl+q++ to end it.

To start Kova with your computer, turn on **Open Kova when you log in** under **Settings**, **Advanced**.
