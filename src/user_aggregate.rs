use crate::filter::{AggregateData, get_biggest};
use crate::node::Node;

use std::collections::HashSet;
use std::path::PathBuf;

const UNKNOWN_OWNER: &str = "(unknown)";

pub fn get_by_user(
    top_level_nodes: Vec<Node>,
    display_data: AggregateData,
    keep_collapsed: HashSet<PathBuf>,
) -> crate::display_node::DisplayNode {
    let root = build_user_root(top_level_nodes);
    let no_filetime = None;
    get_biggest(vec![root], display_data, &no_filetime, keep_collapsed)
}

fn build_user_root(top_level_nodes: Vec<Node>) -> Node {
    let users = collect_users(&top_level_nodes);

    let mut user_nodes = users
        .into_iter()
        .filter_map(|user| build_user_node(&user, &top_level_nodes))
        .collect::<Vec<_>>();

    user_nodes.sort_by(|lhs, rhs| lhs.cmp(rhs).reverse());

    let size = user_nodes.iter().map(|n| n.size).sum();
    Node {
        name: PathBuf::from("(total)"),
        size,
        children: user_nodes,
        owner: None,
        inode_device: None,
        depth: 0,
    }
}

fn collect_users(top_level_nodes: &[Node]) -> HashSet<String> {
    let mut users = HashSet::new();
    for node in top_level_nodes {
        collect_users_from_node(node, &mut users);
    }
    users
}

fn collect_users_from_node(node: &Node, users: &mut HashSet<String>) {
    if node.children.is_empty() {
        let owner = node
            .owner
            .clone()
            .unwrap_or_else(|| UNKNOWN_OWNER.to_string());
        users.insert(owner);
        return;
    }

    for child in &node.children {
        collect_users_from_node(child, users);
    }
}

fn build_user_node(user: &str, top_level_nodes: &[Node]) -> Option<Node> {
    let children = top_level_nodes
        .iter()
        .filter_map(|n| filter_tree_for_user(n, user, 2))
        .collect::<Vec<_>>();

    let size = children.iter().map(|n| n.size).sum();
    if size == 0 {
        return None;
    }

    Some(Node {
        name: PathBuf::from(user),
        size,
        children,
        owner: None,
        inode_device: None,
        depth: 1,
    })
}

fn filter_tree_for_user(node: &Node, user: &str, depth: usize) -> Option<Node> {
    if node.children.is_empty() {
        let owner = node.owner.as_deref().unwrap_or(UNKNOWN_OWNER);
        if owner == user && node.size > 0 {
            return Some(Node {
                name: node.name.clone(),
                size: node.size,
                children: vec![],
                owner: node.owner.clone(),
                inode_device: node.inode_device,
                depth,
            });
        }
        return None;
    }

    let children = node
        .children
        .iter()
        .filter_map(|child| filter_tree_for_user(child, user, depth + 1))
        .collect::<Vec<_>>();

    let size = children.iter().map(|n| n.size).sum();
    if size == 0 {
        return None;
    }

    Some(Node {
        name: node.name.clone(),
        size,
        children,
        owner: None,
        inode_device: node.inode_device,
        depth,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64, owner: Option<&str>) -> Node {
        Node {
            name: PathBuf::from(path),
            size,
            children: vec![],
            owner: owner.map(|s| s.to_string()),
            inode_device: None,
            depth: 0,
        }
    }

    fn dir(path: &str, children: Vec<Node>) -> Node {
        let size = children.iter().map(|n| n.size).sum();
        Node {
            name: PathBuf::from(path),
            size,
            children,
            owner: None,
            inode_device: None,
            depth: 0,
        }
    }

    #[test]
    fn test_collects_owner_sizes() {
        let tree = vec![dir(
            "root",
            vec![
                file("root/a", 10, Some("alice")),
                file("root/b", 5, Some("bob")),
                file("root/c", 7, Some("alice")),
            ],
        )];

        let root = build_user_root(tree);
        assert_eq!(root.size, 22);
        assert_eq!(root.children.len(), 2);
        assert_eq!(root.children[0].name, PathBuf::from("alice"));
        assert_eq!(root.children[0].size, 17);
        assert_eq!(root.children[1].name, PathBuf::from("bob"));
        assert_eq!(root.children[1].size, 5);
    }

    #[test]
    fn test_unknown_owner_bucket() {
        let tree = vec![dir("root", vec![file("root/a", 4, None)])];

        let root = build_user_root(tree);
        assert_eq!(root.children.len(), 1);
        assert_eq!(root.children[0].name, PathBuf::from(UNKNOWN_OWNER));
        assert_eq!(root.children[0].size, 4);
    }
}
