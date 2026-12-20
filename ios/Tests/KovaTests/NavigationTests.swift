import KovaCore
import Testing
@testable import Kova

struct NavigationTests {
    private func names(_ navigation: Navigation) -> [String] {
        navigation.sidebar.map { row in
            switch row {
            case .inbox: "Inbox"
            case .devices(let unread): unread ? "New on devices" : "Devices"
            case .invites(let count): String(count)
            case .header(let title): title
            case .category(_, let name, _): name
            case .parent(_, let name): name
            case .room(let room): room.id
            case .caller(let caller): caller.userId
            }
        }
    }

    private func rooms(_ navigation: Navigation) -> [RoomRow] {
        navigation.sidebar.compactMap { if case .room(let room) = $0 { room } else { nil } }
    }

    @Test func invitesBecomeOneEntryWithDirectMessagesFirst() {
        let rooms = [
            sampleRoom("room-invite").with { $0.invited = true },
            sampleRoom("joined"),
            sampleRoom("dm-invite", direct: true).with { $0.invited = true },
        ]
        let built = navigation(NavigationInput(rooms: rooms, spaces: []))
        #expect(names(built) == ["Inbox", "Devices", "2"])
        #expect(built.invites.map(\.room.id) == ["dm-invite", "room-invite"])
    }

    @Test func directMessagesAndRoomsOutsideSpacesHaveTheirOwnLists() {
        let rooms = [
            sampleRoom("dm", direct: true),
            sampleRoom("space").with { $0.isSpace = true },
            sampleRoom("channel", unread: 3),
            sampleRoom("loose"),
            sampleRoom("adopted").with { $0.parentSpace = ParentSpace(id: "category", via: []) },
        ]
        let spaces = [SpaceSummary(id: "space", name: "S", avatar: nil, rooms: ["channel", "category"])]
        let built = navigation(NavigationInput(rooms: rooms, spaces: spaces))
        #expect(names(built) == ["Inbox", "Devices", directMessages, "dm"])
        #expect(names(navigation(NavigationInput(rooms: rooms, spaces: spaces, place: .rooms))) == ["loose"])
        #expect(built.rail.map(\.place) == [.direct, .rooms, .space("space")])
        #expect(built.rail.map(\.unread) == [false, false, true])
    }

    @Test func mutedRoomsShowNoUnreadStateAndCanBeHidden() {
        let all = [sampleRoom("quiet", unread: 5), sampleRoom("loud", unread: 2)]
        let input = NavigationInput(rooms: all, spaces: [], place: .rooms, muted: ["quiet"])
        #expect(rooms(navigation(input)).map(\.note) == ["", "2"])
        let hidden = NavigationInput(rooms: Array(all.prefix(1)), spaces: [], hideMuted: true, muted: ["quiet"])
        #expect(names(navigation(hidden)) == ["Inbox", "Devices"])
    }

    @Test func aSpaceSplitsLooseRoomsAndKeepsCategories() {
        let lounge = sampleRoom("lounge").with {
            $0.callMembers = [CallMember(userId: "@bob", name: "Bob", avatar: nil)]
        }
        let channels = [
            sampleChannel("lounge", voice: true),
            sampleChannel("general"),
            sampleChannel("Projects", kind: .category),
            sampleChannel("rust", depth: 1),
            sampleChannel("Deep", kind: .category, depth: 1),
            sampleChannel("help", depth: 2),
        ]
        let input = NavigationInput(rooms: [lounge], spaces: [], channels: channels, place: .space("space"))
        let built = navigation(input)
        #expect(
            names(built)
                == ["Text", "general", "Voice", "lounge", "@bob", "Projects", "rust", "Deep", "help"]
        )
        #expect(rooms(built).map(\.level) == [0, 0, 0, 1])
    }

    @Test func aSpaceWithoutJoinedRoomsShowsThemWithAHint() {
        let channels = [sampleChannel("general"), sampleChannel("other")]
        let input = { (joined: [String]) in
            NavigationInput(
                rooms: joined.map { sampleRoom($0) },
                spaces: [],
                channels: channels,
                place: .space("space"),
                showUnjoined: false
            )
        }
        #expect(navigation(input([])).joinHint)
        #expect(names(navigation(input(["general"]))) == ["Text", "general"])
    }

    @Test func roomsOfSpacesYouAreNotInGroupUnderTheSpaceName() {
        let outside = ParentSpace(id: "outside", via: ["example.org"])
        let all = [sampleRoom("first").with { $0.parentSpace = outside }, sampleRoom("loose")]
        let unnamed = navigation(NavigationInput(rooms: all, spaces: [], place: .rooms))
        #expect(unnamed.unnamed == [outside])
        let named = navigation(NavigationInput(rooms: all, spaces: [], place: .rooms, spaceNames: ["outside": "Outside"]))
        #expect(names(named) == ["loose", "Outside", "first"])
    }

    @Test func anOfferMarksTheDirectMessageAndYourOwnDevices() {
        let all = [sampleRoom("bob", direct: true), sampleRoom("eve", direct: true)]
        let input = NavigationInput(rooms: all, spaces: [], offers: ["@bob:localhost", "@me"], userId: "@me")
        let built = navigation(input)
        #expect(names(built).prefix(2) == ["Inbox", "New on devices"])
        #expect(rooms(built).map(\.unread) == [true, false])
        #expect(built.rail.map(\.unread) == [true])
    }
}
