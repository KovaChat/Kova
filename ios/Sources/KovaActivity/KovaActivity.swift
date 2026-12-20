import ActivityKit
import Foundation

public struct CallActivity: ActivityAttributes {
    public struct ContentState: Codable, Hashable {
        public var people: Int
        public var muted: Bool
        public var connecting: Bool
        public var startedAt: Date?

        public init(people: Int, muted: Bool, connecting: Bool, startedAt: Date?) {
            self.people = people
            self.muted = muted
            self.connecting = connecting
            self.startedAt = startedAt
        }
    }

    public var room: String

    public init(room: String) { self.room = room }
}

public struct UploadActivity: ActivityAttributes {
    public struct ContentState: Codable, Hashable {
        public var files: Int
        public var percent: Int

        public init(files: Int, percent: Int) {
            self.files = files
            self.percent = percent
        }
    }

    public var room: String

    public init(room: String) { self.room = room }
}
