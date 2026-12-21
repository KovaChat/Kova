# Other chat apps

Kova can show your chats from Discord, WhatsApp, Telegram, Signal and Slack. Your homeserver makes the connection with a program called a bridge, so it keeps working while Kova is closed, and it works on all your devices.

Kova knows the bridges of [unredacted.org](https://unredacted.org/services/si/matrix/). With an account on another homeserver, ask its admin if there are bridges and follow the [guide of the bridge](https://docs.mau.fi/bridges/index.html).

## Connect an app

1. Open **Settings**, **Other chat apps** and choose **Connect** next to the app.
2. Choose how to log in, and follow the steps.

| App | Ways to log in |
| --- | --- |
| Discord | QR code |
| WhatsApp | QR code or phone number |
| Telegram | QR code or phone number |
| Signal | QR code |
| Slack | Email address |

You scan the QR code with the phone the app is on, so it has to be on another screen. If you only have the phone, use the phone number where that is possible.

Your chats show up over the next minutes. Kova joins the rooms the bridge makes for you. Some direct messages can still show up under **Invites**.

To end the connection, choose **Disconnect** on the same page.

## Before you connect

- The admins of your homeserver run the bridge. They could read what passes through it, also in encrypted rooms.
- Discord does not allow other apps to use your account, and may suspend it for this.
- Kova logs in by writing to the bot of the bridge. You find that conversation in your direct messages. Kova deletes your answers, like codes and passwords, from it when the login ends.
