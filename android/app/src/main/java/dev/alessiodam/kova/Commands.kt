package dev.alessiodam.kova

import dev.alessiodam.kova.compose.ComposerModel
import dev.alessiodam.kova.core.CommandAction
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.core.Moderation
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.picker.GifView
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Ask
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.join

private const val NOT_IN_THREADS = "This command doesn't work in threads yet."
private const val NOT_AN_ADDRESS =
    "Use a room address like #matrix:matrix.org or a matrix.to link."

fun AppState.runCommand(
    action: CommandAction,
    room: RoomSummary,
    rootId: String?,
    composer: ComposerModel,
): String? {
    when (action) {
        is CommandAction.Emote ->
            if (rootId == null) client.sendEmote(action.value) else return NOT_IN_THREADS
        is CommandAction.Text -> composer.sendText(action.value)
        is CommandAction.RandomGif -> {
            if (rootId != null) {
                return NOT_IN_THREADS
            }
            val gif = gifs.random(action.value) ?: return "No favorite GIF matches that tag."
            gifs.send(gif, GifView.Favorites, null)
        }
        is CommandAction.Poll -> overlay = Overlay.NewPoll(composer, action.value)
        is CommandAction.Topic -> client.server(ServerCommand.SetTopic(room.id, action.value))
        is CommandAction.Nick -> client.profile(ProfileCommand.SetName(action.value))
        is CommandAction.Invite ->
            client.server(ServerCommand.Invite(room.id, listOf(action.value)))
        is CommandAction.Direct ->
            client.changeMembership(MembershipChange.StartDirect(action.value))
        is CommandAction.Join -> if (!join(action.value)) return NOT_AN_ADDRESS
        CommandAction.Leave -> overlay = Overlay.Leave(room.id, room.name, room.isDirect)
        is CommandAction.Kick ->
            overlay = Overlay.Reason(moderate(room.id, action.value, Moderation.KICK))
        is CommandAction.Ban ->
            overlay = Overlay.Reason(moderate(room.id, action.value, Moderation.BAN))
        is CommandAction.Unban -> client.server(
            ServerCommand.Moderate(room.id, action.value, Moderation.UNBAN, null),
        )
    }
    return null
}

private fun moderate(roomId: String, userId: String, moderation: Moderation) =
    Ask.Moderate(roomId, userId, userId, moderation)
