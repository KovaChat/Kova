package dev.alessiodam.kova.members

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Member
import dev.alessiodam.kova.core.MemberListing
import dev.alessiodam.kova.core.Roles
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.core.ServerEvent
import dev.alessiodam.kova.core.ServerMember
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.abs

const val MEMBER_PAGE = 50
private const val KEPT_PAGES = 8
private const val SUGGESTED = 20u
private val NextId = AtomicLong(1)

fun nextRequestId(): ULong = NextId.getAndIncrement().toULong()

@Stable
class MembersModel(private val client: ClientInterface, private val roomId: String) {
    var listing by mutableStateOf<MemberListing?>(null)
        private set
    var roles by mutableStateOf<Roles?>(null)
        private set
    var others by mutableIntStateOf(0)
        private set
    val pages = mutableStateMapOf<Int, List<Member>>()
    private var suggested = emptyList<Member>()
    private var suggestable: List<Member>? = null
    private var suggestionId = 0uL
    private var suggestionQuery: String? = null
    var suggestions by mutableIntStateOf(0)
        private set
    private val asked = HashMap<ULong, Int>()
    private var query = ""
    private var also = emptyList<String>()

    val large get() = listing.let { it != null && it.total > it.members.size.toUInt() }

    fun loaded(found: MemberListing) {
        listing = found
        suggestable = null
        if (query.isEmpty()) {
            others = (found.total.toInt() - found.members.size).coerceAtLeast(0)
        }
    }

    fun open(spaceId: String?) {
        if (roles == null) {
            client.server(ServerCommand.LoadRoles(roomId, spaceId))
        }
    }

    fun search(text: String, nicknames: Map<String, String>) {
        val wanted = text.trim().lowercase()
        if (wanted == query) {
            return
        }
        query = wanted
        also = if (wanted.isEmpty()) {
            emptyList()
        } else {
            nicknames.filterValues { it.lowercase().contains(wanted) }.keys.toList()
        }
        pages.clear()
        asked.clear()
        if (large) {
            ask(0)
        }
    }

    fun reload() {
        pages.clear()
        asked.clear()
        ask(0)
    }

    fun suggestable(): List<Member> = suggestable
        ?: (listing?.members.orEmpty() + suggested).distinctBy { it.userId }
            .also { suggestable = it }

    fun suggest(text: String, nicknames: Map<String, String>) {
        if (!large || text == suggestionQuery) {
            return
        }
        suggestionQuery = text
        suggestionId = nextRequestId()
        val named = nicknames.filterValues { it.lowercase().contains(text) }.keys.toList()
        client.server(
            ServerCommand.FindMembers(suggestionId, roomId, text, named, 0u, SUGGESTED),
        )
    }

    fun show(position: Int) {
        val page = position / MEMBER_PAGE
        if (page !in pages && page !in asked.values) {
            ask(page)
        }
        if (pages.size > KEPT_PAGES) {
            pages.keys.filter { abs(it - page) >= KEPT_PAGES / 2 }.forEach(pages::remove)
        }
    }

    fun handle(event: ServerEvent) {
        when (event) {
            is ServerEvent.Roles -> if (event.roomId == roomId) roles = event.roles
            is ServerEvent.MemberPage -> if (event.id == suggestionId) {
                suggested = event.members.map(::member)
                suggestable = null
                suggestions += 1
            } else {
                asked.remove(event.id)?.let { page ->
                    others = event.total.toInt()
                    pages[page] = event.members.map(::member)
                }
            }
            else -> Unit
        }
    }

    fun find(userId: String): Member? =
        listing?.members?.firstOrNull { it.userId == userId }
            ?: pages.values.firstNotNullOfOrNull { page -> page.firstOrNull { it.userId == userId } }

    fun rolesChanged(next: Roles) {
        roles = next
    }

    fun roleName(level: Long): String = roleName(level, roles)

    private fun ask(page: Int) {
        val id = nextRequestId()
        asked[id] = page
        client.server(
            ServerCommand.FindMembers(
                id,
                roomId,
                query,
                also,
                (page * MEMBER_PAGE).toUInt(),
                MEMBER_PAGE.toUInt(),
            ),
        )
    }

    private fun member(found: ServerMember) = Member(
        found.userId,
        found.name,
        found.avatar,
        found.powerLevel,
        listing?.canKickOthers == true,
        listing?.canBanOthers == true,
    )
}
