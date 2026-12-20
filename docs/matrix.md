# Matrix support

Kova supports version 1.19 of the [Matrix spec](https://spec.matrix.org/v1.19/), except for:

- Push notifications on iOS. Messages only arrive there while Kova runs.
- Looking into Matrix as a guest without an account.

## Beyond the spec

These proposals are not part of version 1.19. "Accepted" means that a proposal will be in a later version. The states are from December 2026.

### Connection

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC4186](https://github.com/matrix-org/matrix-spec-proposals/pull/4186): Simplified Sliding Sync | Loads your rooms and messages quickly, also with many rooms. | Accepted. Kova needs a homeserver that supports it. |

### Calls

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC4143](https://github.com/matrix-org/matrix-spec-proposals/pull/4143): MatrixRTC | Group and one-to-one calls that also work with other apps, with encryption in encrypted rooms. | Accepted. Partial: Kova doesn't open call slots, and prefers the older call events of MSC3401. |
| [MSC4196](https://github.com/matrix-org/matrix-spec-proposals/pull/4196): Voice and video calling application for MatrixRTC | Describes a MatrixRTC session as a voice and video call. | Accepted. Partial: one call per room, and Kova always announces it as a voice call. |
| [MSC4195](https://github.com/matrix-org/matrix-spec-proposals/pull/4195): LiveKit transport for MatrixRTC | Sends the sound and video of calls through LiveKit servers. Kova speaks on the server that the first person in the call uses, or on the one of your homeserver, and listens on all others. | Accepted. One homeserver in the call needs LiveKit. The homeservers of the others have to support this too, Synapse does since 1.167. With older ones Kova asks the separate token service of Element Call, if there is one. |
| [MSC3401](https://github.com/matrix-org/matrix-spec-proposals/pull/3401): Native Group VoIP Signalling | Shows who is in a call. Most apps still use this older form. | Replaced by MSC4143. Kova only uses its event for the members. |
| [MSC4354](https://github.com/matrix-org/matrix-spec-proposals/pull/4354): Sticky Events | Lets you join a call in rooms where you can't change the room state. | Accepted. Needs a homeserver that supports it. |
| [MSC4480](https://github.com/matrix-org/matrix-spec-proposals/pull/4480): Sliding Sync Extension: Sticky Events | Shows you the calls that others joined this way. | Open. Needs a homeserver that supports it. |
| [MSC4140](https://github.com/matrix-org/matrix-spec-proposals/pull/4140): Cancellable delayed events | Takes you out of a call when your connection is lost. | Accepted. Without it Kova renews its place in the call every two minutes. If the app crashes, others then see you in the call for up to five minutes. |
| [MSC4075](https://github.com/matrix-org/matrix-spec-proposals/pull/4075): MatrixRTC invites and notifications | Lets a call in a direct message ring. | Open. |
| [MSC4310](https://github.com/matrix-org/matrix-spec-proposals/pull/4310): MatrixRTC decline | Tells the other person that you declined. | Closed as obsolete, but still in use. |
| [MSC3417](https://github.com/matrix-org/matrix-spec-proposals/pull/3417): Call room room type | Creates and shows voice rooms. | Open. |
| [MSC4577](https://github.com/matrix-org/matrix-spec-proposals/pull/4577): Soundboards for MatrixRTC calls | Plays short sounds from shared packs in a call. | Open. Kova doesn't read personal packs from your account. |

### Login and devices

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC4108](https://github.com/matrix-org/matrix-spec-proposals/pull/4108): Sign in and set up encryption with a QR code | Logs in a new device by scanning a code, and moves your encryption keys to it. | Open. Needs a homeserver that supports it. |
| [MSC4388](https://github.com/matrix-org/matrix-spec-proposals/pull/4388): Secure out-of-band channel for sign in with QR | The newer connection between the two devices. | Accepted. Needs a homeserver that supports it. |

### Messages

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC3381](https://github.com/matrix-org/matrix-spec-proposals/pull/3381): Polls | Creates polls, votes and ends them. | Accepted. Kova uses the names from before the proposal was accepted, like other apps. |
| [MSC3245](https://github.com/matrix-org/matrix-spec-proposals/pull/3245): Voice messages | Records voice messages and shows them apart from other audio. | Open. |
| [MSC3246](https://github.com/matrix-org/matrix-spec-proposals/pull/3246): Audio waveform for extensible events | Draws the waveform of a voice message. | Open. |
| [MSC2448](https://github.com/matrix-org/matrix-spec-proposals/pull/2448): BlurHash | Shows a blurred preview until a picture or video has loaded. | Open. |

### Rooms and spaces

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC3230](https://github.com/matrix-org/matrix-spec-proposals/pull/3230): Spaces top level order | Keeps the order of your spaces on all your devices. | Open. |
| [MSC4171](https://github.com/matrix-org/matrix-spec-proposals/pull/4171): Service members | Leaves bots and bridges out of the name of a room without its own name. | Open. Kova only reads it. |
| [MSC3784](https://github.com/matrix-org/matrix-spec-proposals/pull/3784): Room type for policy rooms | Marks the block lists you create. | Accepted. Kova only sets it, and can follow lists without it. |

### Pictures and videos

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC4278](https://github.com/matrix-org/matrix-spec-proposals/pull/4278): Media preview controls | You choose in which rooms pictures and videos load by themselves, also for single rooms and for invites. | Accepted. |
| [MSC4274](https://github.com/matrix-org/matrix-spec-proposals/pull/4274): Inline media galleries | Shows albums that other apps send as one message. | Open. Kova only reads it. It sends every picture as its own message and marks those you send together with `dev.kova.album`. |

### Emoji

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC4027](https://github.com/matrix-org/matrix-spec-proposals/pull/4027): Custom images in reactions | Reacts with custom emoji from a pack. | Open. |

### Profile

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC4247](https://github.com/matrix-org/matrix-spec-proposals/pull/4247): User pronouns | Shows pronouns in profiles and lets you set yours. | Abandoned, but still in use. Needs a homeserver that allows own profile fields. |
| [MSC4427](https://github.com/matrix-org/matrix-spec-proposals/pull/4427): Custom banners for user profiles | Shows a wide picture at the top of profiles and lets you set yours. | Open. Kova sets it under the name `chat.commet.profile_banner`, like other apps. Needs a homeserver that allows own profile fields. |
| [MSC3026](https://github.com/matrix-org/matrix-spec-proposals/pull/3026): Busy presence state | Shows others that you chose **Do not disturb**. | Abandoned. On homeservers without it, others see you as idle. |

### Notifications

| Proposal | What it does in Kova | Notes |
| --- | --- | --- |
| [MSC3930](https://github.com/matrix-org/matrix-spec-proposals/pull/3930): Polls push rules | Your default for notifications also counts for new polls. | Accepted. |

## Kova's own additions

Other apps don't know these types yet. You are welcome to support them.

In messages and rooms:

| Name | Where | Content |
| --- | --- | --- |
| `dev.kova.forwarded` | Field in a message or sticker | Says who wrote a forwarded message: `sender_id`, `sender_name` and `timestamp_ms`. The app that forwards writes it, so it proves nothing. |
| `dev.kova.album` | Field in a picture or video | Marks what was sent together, so Kova shows it as an album: a random `id`, the `index` and the `count`. Other apps show single pictures. |
| `dev.kova.relay` | Field in the events of a one-to-one call, encrypted only | `wanted` says that this side has no relay (TURN). `login` lends a temporary one, with `uris`, `username` and `password`, after the call was answered. |
| `dev.kova.instead_of` | Field in `m.call.invite`, encrypted only | The event ID of the ringing that this direct call answers, because this side can't join the call on a call server. |
| `dev.kova.roles` | State event in a space | Names for power levels: `roles`, a list with `name` and `level`. The rights still come from the power levels. |

In your account data. Your homeserver can read it, unless it says encrypted:

| Name | Content |
| --- | --- |
| `dev.kova.nicknames` | The nicknames you gave to people. |
| `dev.kova.emoji` | `favorites`, `recent`, `quick_reactions` and `skin_tone`. |
| `dev.kova.policy_lists` | `rooms`, the block lists you follow. |
| `dev.kova.notifications` | `mutes` with their end, and `spaces` with the choice for each space. |
| `dev.kova.presence` | `presence`, `status` and `do_not_disturb`, so all your devices show the same. |
| `dev.kova.computers` | The devices that can tell your phone that you are active. |
| `dev.kova.identity_server` | The identity server you agreed to use. |
| `dev.kova.gifs.*` | Your GIF favorites and tags. GIFs from encrypted rooms are stored encrypted. |
| `dev.kova.drafts.encrypted.*` | Your drafts, encrypted. |

Between devices, always encrypted:

| Name | What it does |
| --- | --- |
| `dev.kova.transfer` | Agrees on a file that is sent directly, and lends a relay like `dev.kova.relay` once the file is accepted. |
| `dev.kova.active.ask`, `dev.kova.active.answer` | Your phone asks your computer if you are active there, and stays quiet if you are. |
| `dev.kova.call.leave` | Moves a call from one of your devices to another. |

In calls, `dev.kova.deafened` is the topic of a LiveKit data message. It holds `1` when somebody turned off their sound and `0` when it is on again.
