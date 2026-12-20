use super::*;

record! {
    out Network {
        protocol: String,
        name: String,
        directory_id: Option<String>,
        icon: Option<MediaRef>,
        person_fields: Vec<NetworkField>,
        room_fields: Vec<NetworkField>,
        preset: Vec<NamePair>,
    }
}

record! {
    out NetworkField {
        key: String,
        placeholder: String,
    }
}
