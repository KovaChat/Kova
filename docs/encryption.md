# Encryption and accounts

Messages in encrypted rooms can only be read on the devices of the people in the room. Not even your homeserver can read them. The keys for that are on your devices, so take care of them.

## Recovery key

The recovery key unlocks your encrypted messages on a new device. Set it up under **Settings**, **Encryption**, **Set up recovery**, and keep it somewhere safe, like a password manager.

You can look at it again with **Show recovery key**, on a device that has it. **Change recovery key** makes a new one, and the old one stops working.

!!! warning

    If you lose your recovery key and all your devices, your encrypted messages are gone for good. Neither we nor your homeserver can bring them back.

## Verify a device or a person

Verifying proves that a device or a person is who they claim to be. Both sides scan a code or compare a few emoji.

- **Your own device:** choose **Verify** under **Settings**, **Sessions**. Remove sessions there that you don't know.
- **Another person:** right-click them and choose **Verify**. Do it while you meet or talk to them.

## Who can read your messages

Kova only sends encrypted messages to devices that their owner has verified. So a device that somebody added to an account without permission gets nothing. A line below the message field names the people who have such a device.

Your own device has to be verified too before you can write in encrypted rooms.

Some old apps and bots can't verify themselves. To reach them, turn off **Only send to verified devices** under **Settings**, **Encryption**, **Advanced**. This counts for all rooms of your account on this device.

## Export your keys

**Export keys** saves your message keys to a file, protected with a passphrase. **Import keys** reads such a file, also from Element and other Matrix apps.

## Reset

**Reset encryption** is the last resort when you have no recovery key and no other device. Messages you can't read now stay unreadable, and people need to verify you again.

## Several accounts

Add more accounts under **Settings**, **Accounts**, on any homeserver. You stay logged in to all of them and switch when you want.

## App password

Kova keeps your login in the keyring of your system. On Linux without a keyring it goes into a file that only your user can read. **Ask for a password when Kova starts** under **Settings**, **Accounts** encrypts that file.

Nobody can recover the app password. If you forget it, you have to log in again and unlock your messages with your recovery key.

## Log out

Before you log out of your last device, check that you have your recovery key. Without it you lose your encrypted messages.
