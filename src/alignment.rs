pub fn extend(query: &[u8], reference: &[u8]) -> (usize, usize) {
    let mut best = (0, 0, 0);
    let mut row: [i32; 49] = std::array::from_fn(|j| -2 * j as i32);
    for (i, a) in query.iter().enumerate() {
        let mut diag = row[0];
        row[0] -= 2;
        let mut peak = row[0];
        for (j, b) in reference.iter().enumerate() {
            let score = (diag + if a == b { 2 } else { -3 }).max(row[j].max(row[j + 1]) - 2);
            diag = row[j + 1];
            row[j + 1] = score;
            peak = peak.max(score);
            if score > best.0 {
                best = (score, i + 1, j + 1);
            }
        }
        if peak < best.0 - 12 {
            break;
        }
    }
    (best.1, best.2)
}

#[derive(Clone, Copy)]
struct Block {
    up: u64,
    down: u64,
}

// Myers' bit vectors store adjacent edit-cost differences for 64 columns per word.
fn matrix(q: &[u8], r: &[u8], mut trace: Option<&mut Vec<Block>>) -> usize {
    if q.is_empty() {
        return r.len();
    }
    let width = q.len().div_ceil(64);
    let mut masks = vec![[0u64; 26]; width];
    for (i, &letter) in q.iter().enumerate() {
        masks[i / 64][letter as usize] |= 1 << (i % 64);
    }
    let mut row = vec![Block { up: !0, down: 0 }; width];
    let mut cost = q.len();
    let end = 1 << ((q.len() - 1) % 64);
    for &letter in r {
        let (mut add, mut ins, mut del) = (false, 1, 0);
        for (i, block) in row.iter_mut().enumerate() {
            let eq = masks[i][letter as usize];
            let Block { up, down } = *block;
            let (sum, carry) = (eq & up).carrying_add(up, add);
            add = carry;
            let same = (sum ^ up) | eq | down;
            let inc = down | !(same | up);
            let dec = up & same;
            if i + 1 == width {
                cost += usize::from(inc & end != 0);
                cost -= usize::from(dec & end != 0);
            }
            let h = (inc << 1) | ins;
            block.up = ((dec << 1) | del) | !(h | same);
            block.down = h & same;
            ins = inc >> 63;
            del = dec >> 63;
        }
        if let Some(rows) = &mut trace {
            rows.extend_from_slice(&row);
        }
    }
    cost
}

fn trim<'a>(q: &'a [u8], r: &'a [u8]) -> (usize, &'a [u8], &'a [u8]) {
    let start = q.iter().zip(r).take_while(|(a, b)| a == b).count();
    let (q, r) = (&q[start..], &r[start..]);
    let tail = q
        .iter()
        .rev()
        .zip(r.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (start, &q[..q.len() - tail], &r[..r.len() - tail])
}

pub fn distance(q: &[u8], r: &[u8]) -> usize {
    let (_, q, r) = trim(q, r);
    matrix(q, r, None)
}

/// Offsets of aligned equal letters in the query and the reference.
pub fn equal_letters(query: &[u8], reference: &[u8]) -> Vec<(usize, usize)> {
    let (start, q, r) = trim(query, reference);
    let width = q.len().div_ceil(64);
    let mut trace = Vec::with_capacity(width * r.len());
    matrix(q, r, Some(&mut trace));
    let (mut x, mut y) = (q.len(), r.len());
    let mut found = Vec::new();
    while x > 0 && y > 0 {
        let bit = 1 << ((x - 1) % 64);
        let idx = (y - 1) * width + (x - 1) / 64;
        if trace[idx].up & bit != 0 {
            x -= 1;
        } else {
            y -= 1;
            if y == 0 || trace[idx - width].down & bit == 0 {
                x -= 1;
                if q[x] == r[y] {
                    found.push((start + x, start + y));
                }
            }
        }
    }
    found.reverse();
    (0..start)
        .map(|i| (i, i))
        .chain(found)
        .chain((start + q.len()..query.len()).zip(start + r.len()..reference.len()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrees_with_scalar_edit_distance_across_word_boundaries() {
        let mut seed = 39u32;
        let mut sample = |n| {
            (0..n)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 30) as u8
                })
                .collect::<Vec<_>>()
        };
        for n in [0, 1, 5, 63, 64, 65, 127, 128, 129, 400] {
            for len in [0, 1, 63, 64, 65, 142, 400] {
                let (q, r) = (sample(n), sample(len));
                let mut row: Vec<_> = (0..=n).collect();
                for b in &r {
                    let mut prev = row[0];
                    row[0] += 1;
                    for (j, a) in q.iter().enumerate() {
                        let v = (prev + usize::from(a != b)).min(1 + row[j].min(row[j + 1]));
                        prev = row[j + 1];
                        row[j + 1] = v;
                    }
                }
                assert_eq!(distance(&q, &r), row[n]);
            }
        }
    }
}
