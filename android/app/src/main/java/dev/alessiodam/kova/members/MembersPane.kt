package dev.alessiodam.kova.members

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import dev.alessiodam.kova.core.Member
import dev.alessiodam.kova.core.PresenceInfo
import dev.alessiodam.kova.rooms.presenceColor
import dev.alessiodam.kova.state.PeopleModel
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Avatar
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Header
import dev.alessiodam.kova.ui.IconButton
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.Note
import dev.alessiodam.kova.ui.SectionLabel
import dev.alessiodam.kova.ui.avatarShape

private const val AWAY_ALPHA = 0.5f

@Composable
fun MembersPane(
    model: MembersModel,
    people: PeopleModel,
    rows: List<MemberRow>,
    search: TextFieldState,
    onBack: () -> Unit,
    onInvite: (() -> Unit)?,
    onOpen: (Member) -> Unit,
) {
    val total = model.listing?.total?.toInt() ?: 0
    Column(
        Modifier
            .fillMaxSize()
            .background(Palette.Surface)
            .imePadding(),
    ) {
        val count = if (total == 1) "1 person" else "%,d people".format(total)
        Header("Members", detail = count, background = Palette.Surface, back = onBack) {
            onInvite?.let { IconButton(Icons.AccountPlus, "Invite people", it) }
        }
        Field(
            search,
            "Find a member",
            Modifier.padding(Sizes.FieldPadding),
            keyboard = Keyboards.Search,
            icon = Icons.Search,
        )
        if (rows.isEmpty() && model.others == 0 && model.listing != null) {
            Note("Nobody here matches.")
        }
        LazyColumn(
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = Sizes.Gap,
                end = Sizes.Gap,
                bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding(),
            ),
        ) {
            items(rows, ::keyOf, { it::class }) { row ->
                when (row) {
                    is MemberRow.Group -> SectionLabel("${row.title} ${row.count}")
                    is MemberRow.Person ->
                        PersonRow(row.member, row.name, people.presence[row.member.userId], onOpen)
                }
            }
            if (model.large && model.others > 0) {
                item("others") { SectionLabel("Member %,d".format(model.others)) }
                items(model.others, { "other $it" }, { MemberRow.Person::class }) { position ->
                    OtherRow(model, people, position, onOpen)
                }
            }
        }
    }
}

private fun keyOf(row: MemberRow) = when (row) {
    is MemberRow.Group -> "group ${row.title}"
    is MemberRow.Person -> row.member.userId
}

@Composable
private fun OtherRow(
    model: MembersModel,
    people: PeopleModel,
    position: Int,
    onOpen: (Member) -> Unit,
) {
    val member = model.pages[position / MEMBER_PAGE]?.getOrNull(position % MEMBER_PAGE)
    if (member == null) {
        LaunchedEffect(position / MEMBER_PAGE, model.pages.size) { model.show(position) }
        ListRow("", leading = {
            Box(
                Modifier
                    .size(Sizes.AvatarTimeline)
                    .background(Palette.Field, avatarShape()),
            )
        })
    } else {
        val name = people.name(member.userId, member.name)
        PersonRow(member, name, people.presence[member.userId], onOpen)
    }
}

@Composable
private fun PersonRow(
    member: Member,
    name: String,
    info: PresenceInfo?,
    onOpen: (Member) -> Unit,
) {
    val online = isOnline(info)
    ListRow(
        name,
        detail = info?.status?.takeIf { online },
        color = if (online) Palette.sender(member.userId) else Palette.Dim,
        onClick = { onOpen(member) },
        leading = {
            Avatar(
                member.userId,
                member.avatar,
                Sizes.AvatarTimeline,
                Modifier.alpha(if (online) 1f else AWAY_ALPHA),
                presence = presenceColor(info?.presence),
                around = Palette.Surface,
            )
        },
    )
}
