# Privacy

Kova is a Matrix client. It has no ads, no analytics and no tracking. We run two servers for it: the [push server](#push-notifications) for Android, and one for [problem reports](#problem-reports), which only gets something if you agree.

## What leaves your device

- **Your homeserver** gets everything a Matrix account needs: your login, your messages, your files, your contacts and your settings that sync. Messages in encrypted rooms are encrypted on your device before they leave it. Your homeserver's own privacy policy applies to what it stores.
- **Pictures and videos** can hold where they were taken, a name or a serial number. Kova looks for these before it sends a JPEG, PNG, WebP, GIF, HEIC, AVIF, MP4 or MOV file and asks if it should remove them. Turn on **Always remove location data** under **Settings**, **Privacy** to remove them without asking. Kova always removes them from profile, room and space pictures, banners, emoji and stickers. It does not check PDF or office files.
- **Files you send directly** go from device to device, encrypted. Both devices see each other's IP address after the file is accepted, unless you hide yours in the settings. If the devices can't reach each other, the encrypted file goes through the relay of one of your homeservers.
- **Calls** normally go through call servers. When you join a call, Kova connects to the call server of every homeserver that somebody in the call uses. Their operators see your IP address, other people in the call don't. The token service of Element Call also gets your user ID and a proof for it that soon runs out. Before you join, no call server of somebody else hears from you. If two people can't meet on a call server, a one-to-one call connects both devices directly, and each sees the IP address of the other. To avoid that, turn on **In calls** under **Settings**, **Privacy**, **Hide my IP address**. The call then takes a detour, so expect more delay, and worse sound and video if the relay is far away or busy.
- **The relay of your homeserver** helps two devices that can't reach each other. If you have one and the other person doesn't, Kova lends them your temporary login for it. This only happens in a one-to-one call in an encrypted direct message, after it was answered, and for a file sent directly, after it was accepted. The login is sent encrypted, works for a day at most, and gives no access to your account. Kova never lends a login that doesn't show when it ends, because that could be a fixed password. Whoever runs a relay sees the IP addresses of both devices. So if you hide your IP address, Kova only uses the relay of your own homeserver. If it has none, Kova doesn't start or answer one-to-one calls without a call server, and doesn't send or receive files directly.
- **Push notifications** on Android go through our push server and Google. They never contain your messages. [More below](#push-notifications).
- **Emails about missed messages** are off unless you turn them on. Your homeserver then sends them to your email address. They contain names, room names and the text of messages, so your email provider can read them. Messages from encrypted rooms only show up as "Encrypted message".
- **Other chat apps** only get involved when you connect one. Your homeserver then logs in to it for you, and its admins could read what passes through the connection. [More about it](bridges.md).
- **Link previews** are made by your homeserver. In encrypted rooms this is off unless you turn it on in the settings. You can turn link previews off completely.
- **Links that point straight to a picture or GIF**, and GIF links from Tenor, Giphy, Klipy and Imgur, are shown by loading them straight from that site, also in encrypted rooms. Kova only does this over HTTPS and never from an address in your own network. That site sees your IP address. Turning link previews off stops this too.
- **Videos and sounds in link previews** load straight from their site, but only after you press play or save them. Kova doesn't open a web page for that, so there are no cookies and no scripts. The site sees your IP address. For a video on Bluesky, that is Bluesky and the server of the person who posted it.
- **Klipy GIF search** only works after you add your own Klipy key. Your searches, and which GIF you send, then go to Klipy.
- **Problem reports** go to our own server, only if you agree. [More below](#problem-reports).
- **Update checks** ask GitHub once a day for a new version. GitHub sees your IP address. The web version asks the server it came from instead.
- **The web version** at `web.kova.alessiodam.dev` comes from GitHub, which sees your IP address when it loads. Your login and your keys stay in your browser.
- **The download buttons on this website** ask GitHub for the newest version. GitHub also hosts this website and sees your IP address.
- **Links you open** go to your browser or to the app that handles them.

## Push notifications

While Kova is closed, messages and calls reach your Android phone through Google's push service, Firebase Cloud Messaging. For each notification, your homeserver tells our push server at `kova-push.alessiodam.dev`, which passes it on to Google. Google then wakes Kova, and Kova gets the message itself straight from your homeserver.

**What our push server and Google get:** the push token that Google gave your phone, the ID of the room, the ID of the message and the number of unread messages. Kova asks your homeserver to leave out everything else, so the text and the sender are not included. Google also sees the IP address of your phone, and [its own privacy policy](https://policies.google.com/privacy) applies.

**What our push server keeps:** it has no database and does not store notifications. Its logs hold the time of each request, the IP address of the homeserver that sent it, and errors. New entries replace the oldest ones.

**How to turn it off:** open Settings, Notifications and turn off "While Kova is closed". Messages and calls then only arrive while Kova is open.

Kova on computers and on iOS does not use push notifications, and neither does an Android app you build without your own Firebase settings.

## Problem reports

When you open Kova for the first time, it asks if it may send anonymous reports when something goes wrong. They help the development of Kova by a LOT, because without them nobody knows what went wrong. Until you say yes, Kova neither stores nor sends any.

**When Kova makes a report:** when it crashes, when it freezes, when the system closes it because it uses too much memory, and when it can't do something for a reason it doesn't know. Common cases, like no connection or a homeserver that refuses something, make no report.

**What a report contains:**

- what Kova tried to do, like "join the call", the kind of error and the place in the code
- after a crash, the names of the functions that led there
- the version of Kova, its release channel and the commit it was built from
- your system, its version and the type of processor
- on a phone, its model
- on a computer, the graphics card and its driver, and on Linux also the distribution, the kernel version and the desktop
- the time and a random number for the report

**What it never contains:** your messages, names, rooms, files, account, homeserver or an ID of your device. The text of an error can hold such details, so it is left out unless it is a fixed sentence from the code. Kova never sends the contents of its memory.

**Where it goes:** to `kova-glitches.alessiodam.dev`, where we run [GlitchTip](https://glitchtip.com), an open source tool, ourselves. Our server does not store your IP address, and it deletes reports after 30 days. The connection goes through Cloudflare, which can see your IP address and the report. [Its own privacy policy](https://www.cloudflare.com/privacypolicy/) applies.

**When it is sent:** right away, or the next time Kova starts after a crash. The report is then deleted from your device.

**How crashes are found:** some crashes end Kova before it can write anything. Your system keeps its own record of those, and Kova reads the one about itself at the next start. It only takes the functions and the kind of crash from it.

**How to turn it off:** open **Settings**, **Privacy** and turn off **Send anonymous problem reports**. Reports that were not sent yet are deleted right away.

## What stays on your device

Your encryption keys, your recovery key and your login stay on your device, in its secure key store. Cached messages and media stay in the app's own storage and are deleted when you log out or delete the app.

## Your account

You can deactivate your Matrix account in Kova under Settings, Account. Your homeserver then deletes or keeps your data according to its own rules.

## Contact

Questions about this policy go to the issue tracker at https://github.com/KovaChat/Kova/issues.
