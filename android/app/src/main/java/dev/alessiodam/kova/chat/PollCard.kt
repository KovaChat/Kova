package dev.alessiodam.kova.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.unit.dp
import dev.alessiodam.kova.core.MessageId
import dev.alessiodam.kova.core.Poll
import dev.alessiodam.kova.core.PollAnswer
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.CheckMark
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.RadioMark
import dev.alessiodam.kova.ui.Text
import dev.alessiodam.kova.ui.TextLink

private val PollWidth = 420.dp

fun chosenAfter(poll: Poll, tapped: PollAnswer): List<String>? {
    val many = poll.maxChoices > 1u
    val chosen = poll.answers
        .filter { if (it.id == tapped.id) !it.mine else many && it.mine }
        .map { it.id }
    return chosen.takeIf { it.size <= poll.maxChoices.toInt().coerceAtLeast(1) }
}

fun showsResults(poll: Poll, canVote: Boolean) =
    poll.ended || poll.disclosed && (!canVote || poll.answers.any { it.mine })

fun pollFooter(poll: Poll, canVote: Boolean): String {
    val votes = if (poll.voters == 1u) "1 vote" else "${poll.voters} votes"
    return votes + when {
        poll.ended -> ". The poll has ended."
        !canVote -> if (poll.disclosed) "." else ". Results show when the poll ends."
        poll.answers.any { it.mine } -> ". Tap your answer again to take it back."
        poll.maxChoices > 1u -> ". Choose up to ${poll.maxChoices} answers."
        poll.disclosed -> ". Vote to see the results."
        else -> ". Results show when the poll ends."
    }
}

@Composable
fun PollCard(poll: Poll, id: MessageId, own: Boolean) {
    val actions = LocalChatActions.current
    val canVote = actions.rights.allows(RoomRights::vote)
    Column(
        Modifier
            .padding(top = Sizes.Gap / 2)
            .widthIn(max = PollWidth)
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Surface)
            .padding(Sizes.FieldPadding),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
            Glyph(Icons.Poll)
            Text(poll.question, style = LocalType.current.strong)
        }
        poll.answers.forEach { Answer(poll, it, id, canVote) }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(pollFooter(poll, canVote), Modifier.weight(1f), style = LocalType.current.small)
            if (own && !poll.ended && actions.rights.allows(RoomRights::endPolls)) {
                TextLink("End poll", { actions.endPoll(id) })
            }
        }
    }
}

@Composable
private fun Answer(poll: Poll, answer: PollAnswer, id: MessageId, canVote: Boolean) {
    val actions = LocalChatActions.current
    val results = showsResults(poll, canVote)
    val total = poll.answers.sumOf { it.votes }
    val most = poll.answers.maxOf { it.votes }
    val leading = poll.ended && most > 0u && answer.votes == most
    val share = if (results && total > 0u) answer.votes.toFloat() / total.toFloat() else 0f
    val bar = if (answer.mine || leading) Palette.Selected else Palette.Line
    val vote = chosenAfter(poll, answer).takeIf { !poll.ended && canVote }
    Row(
        Modifier
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Field)
            .drawBehind { drawRect(bar, size = size.copy(width = size.width * share)) }
            .messageTap("Vote", enabled = vote != null) {
                vote?.let { actions.vote(id, it) }
            }
            .defaultMinSize(minHeight = Sizes.Row)
            .padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap),
        horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        when {
            !canVote -> Unit
            poll.maxChoices > 1u -> CheckMark(answer.mine)
            else -> RadioMark(answer.mine)
        }
        Text(
            answer.text,
            Modifier.weight(1f),
            color = if (answer.mine) Palette.TextBright else Palette.Text,
        )
        if (results) {
            Text(answer.votes.toString(), style = LocalType.current.small)
        }
    }
}
