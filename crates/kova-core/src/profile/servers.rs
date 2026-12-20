use std::sync::Arc;

use matrix_sdk_ui::spaces::SpaceService;
use rustc_hash::FxHashSet;

use crate::spaces::space_name;

const TOP_LEVEL: u8 = 0;

pub struct Node {
    level: u8,
    id: Arc<str>,
    name: Arc<str>,
    descendants: Vec<Arc<str>>,
}

pub struct Server {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub rooms: FxHashSet<Arc<str>>,
}

pub async fn load(spaces: &SpaceService) -> Vec<Server> {
    let nodes: Vec<Node> = spaces
        .space_filters()
        .await
        .into_iter()
        .map(|filter| Node {
            level: filter.level,
            id: filter.space_room.room_id.as_str().into(),
            name: space_name(&filter.space_room),
            descendants: filter
                .descendants
                .iter()
                .map(|id| Arc::from(id.as_str()))
                .collect(),
        })
        .collect();
    group(&nodes)
}

fn group(nodes: &[Node]) -> Vec<Server> {
    nodes
        .iter()
        .filter(|node| node.level == TOP_LEVEL)
        .map(|top| {
            let mut rooms: FxHashSet<Arc<str>> = top.descendants.iter().cloned().collect();
            for nested in nodes
                .iter()
                .filter(|node| node.level > TOP_LEVEL && top.descendants.contains(&node.id))
            {
                rooms.extend(nested.descendants.iter().cloned());
            }
            rooms.insert(top.id.clone());
            Server {
                id: top.id.clone(),
                name: top.name.clone(),
                rooms,
            }
        })
        .collect()
}

impl Server {
    pub fn is_mutual(&self, joined: &FxHashSet<Arc<str>>) -> bool {
        self.rooms.iter().any(|room| joined.contains(room))
    }
}

pub fn mutual(servers: &[Server], joined: &FxHashSet<Arc<str>>) -> Vec<Arc<str>> {
    servers
        .iter()
        .filter(|server| server.is_mutual(joined))
        .map(|server| server.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {

    use super::*;

    fn node(level: u8, id: &str, descendants: &[&str]) -> Node {
        Node {
            level,
            id: id.into(),
            name: id.to_uppercase().into(),
            descendants: descendants.iter().map(|id| Arc::from(*id)).collect(),
        }
    }

    #[test]
    fn servers_include_rooms_inside_categories() {
        let nodes = [
            node(0, "a", &["general", "category"]),
            node(1, "category", &["voice"]),
            node(0, "b", &["other"]),
        ];
        let servers = group(&nodes);
        assert_eq!(servers.len(), 2);
        assert!(servers[0].rooms.contains("voice"));
        assert!(servers[0].rooms.contains("a"));
        assert!(!servers[1].rooms.contains("voice"));
    }

    #[test]
    fn mutual_servers_are_those_with_a_shared_room() {
        let servers = group(&[
            node(0, "a", &["general", "category"]),
            node(1, "category", &["voice"]),
            node(0, "b", &["other"]),
            node(0, "c", &[]),
        ]);
        let joined: FxHashSet<Arc<str>> = ["voice", "c"].into_iter().map(Arc::from).collect();
        let names = mutual(&servers, &joined);
        assert_eq!(names, vec![Arc::from("A"), Arc::from("C")]);
    }
}
