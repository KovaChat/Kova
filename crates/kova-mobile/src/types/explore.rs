use super::*;

record! {
    out DirectoryPage {
        rooms: Vec<PublicRoom>,
        next: Option<String>,
    }
}

record! {
    in DirectoryQuery {
        server: Option<String>,
        search: String,
        spaces_only: bool,
        since: Option<String>,
        network: Option<String>,
    }
}

choice! {
    in ExploreCommand {
        Search { id: u64, query: DirectoryQuery },
        People { id: u64, term: String },
        LoadIgnored,
        LoadNetworks,
        FindOnNetwork { id: u64, protocol: String, rooms: bool, fields: Vec<FieldValue> },
        Preview(value: String),
        SpaceName { id: String, via: Vec<String> },
    }
}

choice! {
    out ExploreEvent {
        Page { id: u64, page: DirectoryAnswer },
        Ignored(value: Vec<Person>),
        Networks(value: NetworksAnswer),
        FoundOnNetwork { id: u64, found: FoundAnswer },
        People { id: u64, people: PeopleAnswer },
        Preview { space_id: String, rooms: RoomsAnswer },
        SpaceName { space_id: String, name: Option<String> },
    }
}

record! {
    out PublicRoom {
        id: String,
        name: String,
        alias: Option<String>,
        topic: String,
        members: u64,
        avatar: Option<MediaRef>,
        is_space: bool,
    }
}
