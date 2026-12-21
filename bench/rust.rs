mod diff {
    pub fn diff(old: &[u32], new: &[u32]) -> Vec<Option<u32>> {
        let mut ops = Vec::new();
        for &node in new {
            let i = ops.len();
            ops.push(if i < old.len() && old[i] == node {
                None
            } else {
                Some(node)
            });
        }
        ops
    }
}

include!("measure.rs");
