# Messages

Right-click a message for everything you can do with it. On the phone, press and hold it.

## Write

++enter++ sends, ++shift+enter++ starts a new line. To fix your last message, press ++up++ in an empty message box.

Kova understands Markdown:

| You write | You get |
| --- | --- |
| `**bold**` | **bold** |
| `*italic*` | *italic* |
| `~~old~~` | Crossed out |
| `<u>important</u>` | Underlined |
| `` `code` `` | `code` |
| `[text](https://example.org)` | A link |
| <code>&#124;&#124;secret&#124;&#124;</code> | A spoiler, hidden until someone clicks it |

These go at the start of a line:

| You write | You get |
| --- | --- |
| `# Title` | A heading, up to `######` for smaller ones |
| `-# by the way` | Small gray text |
| `> quote` | A quote, `>>` for a quote in a quote |
| `- item` | A list, two spaces before the `-` put it one level deeper |
| `3. item` | A numbered list that starts at 3 |
| `- [ ] task`, `- [x] task` | An open and a finished task |
| `---` with an empty line above | A line across the message |

For a table, put <code>&#124;</code> between the cells and a line of dashes below the first row:

```
| Day | Who |
| --- | --- |
| Monday | Bob |
```

To show one of these characters as it is, write `\` before it.

### Code

Three backticks before and after several lines make a code block. Write the language after the first three, like ` ```rust `, and Kova colors the code. It knows about 40 languages and formats, such as Python, JavaScript, C, Java, Kotlin, Swift, Go, SQL, shell scripts, JSON, YAML, HTML and diffs.

A long block shows its first lines. Choose **Show more lines** below them to open it. The copy button always copies the whole block.

### Links

Kova shows a preview for up to five links in a message. Put a link in `<` and `>`, like `<https://example.org>`, to send it without a preview. Videos that a site offers as a file play in Kova. For the others, like YouTube, TikTok, Instagram and X, the preview has a button that opens them.

Type `@` to mention a person, `@room` to mention everyone, `#` to link a room and `:` for an emoji.

## Send more than text

Use the buttons next to the message box to send files, voice messages of up to 30 minutes, polls and places. On a computer you can also drop files into the chat or paste them with ++ctrl+v++.

Kova never reads where you are. To share a place, paste a map link or coordinates.

## Continue on another device

A message you started on one device waits in the message box on your others. Kova encrypts these drafts, so your homeserver can't read them. This works on devices that have your [recovery key](encryption.md). Files you attached stay on the device.

## Send a file directly

In a direct message, **Send directly** sends a file of any size straight to the other person, without storing it on a homeserver. It shows up in the conversation like a message, and the other person presses **Save** there. Both of you need Kova open, and the other person has 2 minutes to answer. Only your two devices remember these files in the conversation, other Matrix apps don't show them.

To send a file to yourself, open **My devices** above your direct messages.

The two devices connect to each other, so each one sees the IP address of the other once the file is accepted. To avoid that, turn on **In direct files** under **Settings**, **Privacy**, **Hide my IP address**. This needs a relay on your homeserver, and the setting says if yours has one.

## Reply, react and forward

- **Reply** answers a message in the room. **Create thread** starts a side conversation, so the room stays tidy.
- **React** with any emoji. You choose the ones shown first under **Settings**, **Emoji**.
- **Forward** sends a message to another room. Kova asks first if that room is not encrypted.
- **Pin** keeps a message in the list of pinned messages at the top of the room.
- **Edit** and **Delete** change it for everyone. Click **Edited** to see the older versions.

## Search

Press ++ctrl+f++ to search this room, this space or all rooms. Add filters to find it faster:

| Filter | Finds |
| --- | --- |
| `from:bob` | Messages from Bob |
| `in:general` | Messages in a room |
| `has:image`, `has:file`, `has:link` | Messages with one of these |
| `before:2026-12-01`, `after:2026-11-01` | Messages from a time |

Use quotes for words that belong together: `in:"Old Workshop" "lunch plans"`.

Your homeserver can't read encrypted rooms, so Kova searches those on your device, newest messages first. Choose **Keep looking** to go further back.

## Commands

Type `/` at the start of a message:

| Command | What it does |
| --- | --- |
| `/me <action>` | Describes what you are doing |
| `/shrug`, `/tableflip`, `/unflip`, `/lenny` | Adds the face to your message |
| `/rgif [tag]` | Sends a random GIF from your favorites |
| `/poll [question]` | Starts a poll |
| `/topic <text>` | Changes the topic of the room |
| `/nick <name>` | Changes your display name |
| `/invite`, `/kick`, `/ban`, `/unban <user ID>` | Invites, removes, bans or unbans someone |
| `/dm <user ID>` | Starts a direct message |
| `/join <address>` | Joins a room |
| `/leave` | Leaves the room |

To send a message that starts with `/`, write `//`.
