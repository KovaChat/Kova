package dev.alessiodam.kova.chat

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.members.MembersModel
import dev.alessiodam.kova.state.PeopleModel
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.Sheet

fun readersOf(rows: List<ChatRow>, message: String): List<String> =
    rows.dropWhile { it !is ChatRow.Text || it.message.id.value != message }
        .flatMap { (it as? ChatRow.Text)?.message?.readBy.orEmpty() }
        .distinct()

@Composable
fun ReadersSheet(
    readers: List<String>,
    people: PeopleModel,
    members: MembersModel?,
    onOpen: (String, String) -> Unit,
    onClosed: () -> Unit,
) {
    Sheet(onClosed, title = "Read by") { sheet ->
        if (readers.isEmpty()) {
            Note("Nobody has read this yet.")
        }
        readers.forEach { userId ->
            val member = members?.find(userId)
            val name = people.name(userId, member?.name ?: localPart(userId))
            ListRow(
                name,
                onClick = { sheet.close { onOpen(userId, name) } },
                leading = { Avatar(userId, member?.avatar, Sizes.AvatarList) },
            )
        }
    }
}
