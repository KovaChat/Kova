package dev.alessiodam.kova.rooms

import dev.alessiodam.kova.core.CallMember
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.ParentSpace
import dev.alessiodam.kova.core.SpaceSummary
import dev.alessiodam.kova.sampleChannel
import dev.alessiodam.kova.sampleRoom
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NavigationTest {
    private fun names(navigation: Navigation) = navigation.sidebar.map { row ->
        when (row) {
            SidebarRow.Inbox -> "Inbox"
            is SidebarRow.MyDevices -> "Devices"
            is SidebarRow.Invites -> row.count.toString()
            is SidebarRow.Header -> row.title
            is SidebarRow.Category -> row.name
            is SidebarRow.Parent -> row.name
            is SidebarRow.Room -> row.room.id
            is SidebarRow.Caller -> row.userId
        }
    }

    @Test
    fun invitesBecomeOneEntryWithDirectMessagesFirst() {
        val rooms = listOf(
            sampleRoom("room-invite").copy(invited = true),
            sampleRoom("joined"),
            sampleRoom("dm-invite", direct = true).copy(invited = true),
        )
        val navigation = navigation(NavigationInput(rooms, emptyList()))
        assertEquals(listOf("Inbox", "Devices", "2"), names(navigation))
        assertEquals(listOf("dm-invite", "room-invite"), navigation.invites.map { it.room.id })
    }

    @Test
    fun directMessagesAndRoomsOutsideSpacesHaveTheirOwnLists() {
        val rooms = listOf(
            sampleRoom("dm", direct = true),
            sampleRoom("space").copy(isSpace = true),
            sampleRoom("channel", unread = 3),
            sampleRoom("loose"),
            sampleRoom("adopted").copy(parentSpace = ParentSpace("category", emptyList())),
        )
        val spaces = listOf(SpaceSummary("space", "S", null, listOf("channel", "category")))
        val navigation = navigation(NavigationInput(rooms, spaces))
        assertEquals(listOf("Inbox", "Devices", DIRECT_MESSAGES, "dm"), names(navigation))
        val loose = NavigationInput(rooms, spaces, place = RailPlace.Rooms)
        assertEquals(listOf("loose"), names(navigation(loose)))
        val places = listOf(RailPlace.Direct, RailPlace.Rooms, RailPlace.Space("space"))
        assertEquals(places, navigation.rail.map { it.place })
        assertEquals(listOf(false, false, true), navigation.rail.map { it.unread })
    }

    @Test
    fun mutedRoomsShowNoUnreadStateAndCanBeHidden() {
        val rooms = listOf(sampleRoom("quiet", unread = 5), sampleRoom("loud", unread = 2))
        val input = NavigationInput(rooms, emptyList(), place = RailPlace.Rooms, muted = setOf("quiet"))
        val rows = navigation(input).sidebar.filterIsInstance<SidebarRow.Room>()
        assertEquals(listOf("", "2"), rows.map { it.room.note })
        val hidden = NavigationInput(
            rooms.take(1),
            emptyList(),
            muted = setOf("quiet"),
            hideMuted = true,
        )
        assertEquals(listOf("Inbox", "Devices"), names(navigation(hidden)))
    }

    @Test
    fun aSpaceSplitsLooseRoomsAndKeepsCategories() {
        val lounge = sampleRoom("lounge").copy(callMembers = listOf(CallMember("@bob", "Bob", null)))
        val channels = listOf(
            sampleChannel("lounge", voice = true),
            sampleChannel("general"),
            sampleChannel("Projects", ChannelKind.CATEGORY),
            sampleChannel("rust", depth = 1),
            sampleChannel("Deep", ChannelKind.CATEGORY, 1),
            sampleChannel("help", depth = 2),
        )
        val input = NavigationInput(listOf(lounge), emptyList(), channels, RailPlace.Space("space"))
        val navigation = navigation(input)
        assertEquals(
            listOf("Text", "general", "Voice", "lounge", "@bob") +
                listOf("Projects", "rust", "Deep", "help"),
            names(navigation),
        )
        val levels = navigation.sidebar.filterIsInstance<SidebarRow.Room>()
        assertEquals(listOf(0, 0, 0, 1), levels.map { it.room.level })
    }

    @Test
    fun aSpaceWithoutJoinedRoomsShowsThemWithAHint() {
        val channels = listOf(sampleChannel("general"), sampleChannel("other"))
        val input = { joined: List<String> ->
            NavigationInput(
                joined.map { sampleRoom(it) },
                emptyList(),
                channels,
                RailPlace.Space("space"),
                showUnjoined = false,
            )
        }
        assertTrue(navigation(input(emptyList())).joinHint)
        assertEquals(listOf("Text", "general"), names(navigation(input(listOf("general")))))
    }

    @Test
    fun roomsOfSpacesYouAreNotInGroupUnderTheSpaceName() {
        val outside = ParentSpace("outside", listOf("example.org"))
        val rooms = listOf(sampleRoom("first").copy(parentSpace = outside), sampleRoom("loose"))
        val unnamed = navigation(NavigationInput(rooms, emptyList(), place = RailPlace.Rooms))
        assertEquals(listOf(outside), unnamed.unnamed)
        val names = mapOf<String, String?>("outside" to "Outside")
        val input = NavigationInput(rooms, emptyList(), place = RailPlace.Rooms, spaceNames = names)
        val named = navigation(input)
        assertEquals(listOf("loose", "Outside", "first"), names(named))
    }
}
