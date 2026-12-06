//! Fork: vector layers whose network has no regions but whose fills show get their closed
//! contours filled. Figma fills closed contours with no explicit regions (observed on a synthetic
//! red rectangle whose public `vectorPaths` windingRule is NONE, as a clipboard paste carries it
//! without `fillGeometry`). The `.fig` mapping lives in craft-fig now, so this runs on the imported
//! document instead of the decoded network. Simple cycles only, without changing vertex/segment
//! indices or point styles; open or branched runs stay open.

use figcraft_doc::{Document, NodeKind, Region, VectorNetwork, WindingRule};

/// Fill the closed contours of every vector layer of `doc` that shows a fill and has no regions.
pub(super) fn fill(doc: &mut Document) {
    let ids: Vec<_> = doc
        .nodes()
        .filter(|n| n.fills.iter().any(|f| f.visible))
        .filter(|n| matches!(&n.kind, NodeKind::Vector { network } if network.regions.is_empty() && !network.segments.is_empty()))
        .map(|n| n.id)
        .collect();
    for id in ids {
        let Ok(n) = doc.get_mut(id) else { continue };
        if let NodeKind::Vector { network } = &mut n.kind
            && let Some(region) = closed_contours(network)
        {
            network.regions.push(region);
        }
    }
}

/// The region of `net`'s simple closed cycles, `None` when it has none.
pub(super) fn closed_contours(net: &VectorNetwork) -> Option<Region> {
    let mut adjacent = vec![Vec::new(); net.vertices.len()];
    for (i, s) in net.segments.iter().enumerate() {
        for v in [s.a, s.b] {
            if let Some(edges) = adjacent.get_mut(v) {
                edges.push(i);
            }
        }
    }
    let mut used = vec![false; net.segments.len()];
    let mut loops = Vec::new();
    for (first, s) in net.segments.iter().enumerate() {
        if used.get(first).copied().unwrap_or(true) {
            continue;
        }
        let (mut edge, mut at) = (first, s.a);
        let start = at;
        let mut path = Vec::new();
        while let Some(segment) = net.segments.get(edge) {
            let Some(seen) = used.get_mut(edge).filter(|seen| !**seen) else { break };
            *seen = true;
            if adjacent.get(at).is_none_or(|edges| edges.len() != 2) {
                break;
            }
            path.push(edge);
            at = if segment.a == at { segment.b } else { segment.a };
            if at == start {
                loops.push(path);
                break;
            }
            let Some(next) = adjacent.get(at).filter(|edges| edges.len() == 2).and_then(|edges| edges.iter().find(|i| **i != edge)).copied() else {
                break;
            };
            edge = next;
        }
    }
    (!loops.is_empty()).then(|| Region { loops, winding: WindingRule::NonZero, ..Region::default() })
}

#[cfg(test)]
mod tests {
    use figcraft_doc::{Segment, VectorNetwork, Vertex};

    use super::closed_contours;

    fn net(points: &[(f64, f64)], segments: &[(usize, usize)]) -> VectorNetwork {
        VectorNetwork {
            vertices: points.iter().map(|&(x, y)| Vertex::new(x, y)).collect(),
            segments: segments.iter().map(|&(a, b)| Segment::line(a, b)).collect(),
            regions: Vec::new(),
        }
    }

    #[test]
    fn a_closed_square_is_filled_and_an_open_line_is_not() {
        let square = net(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], &[(0, 1), (1, 2), (2, 3), (3, 0)]);
        let region = closed_contours(&square).expect("a loop");
        assert_eq!(region.loops, vec![vec![0, 1, 2, 3]]);
        let open = net(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], &[(0, 1), (1, 2)]);
        assert!(closed_contours(&open).is_none());
        // Out-of-range indices never panic.
        let junk = net(&[(0.0, 0.0)], &[(0, 7), (7, 0)]);
        assert!(closed_contours(&junk).is_none());
    }
}
