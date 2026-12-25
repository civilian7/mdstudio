//! 글자로 그린 **박스 표**의 세로 테두리를 맞춘다. 원본 COMPONENT `TextEditor.BoxTable`(`SCAlignBoxTable`).
//!
//! 왜 어긋나는가: 여백을 **글자 수**로 채운 파일이라 한글(두 칸)이 든 줄마다 닫는 테두리가 밀린다.
//! 원본 규칙을 그대로 옮겼다(머리말 요약):
//! - 박스 문자(U+2500 블록)만 테두리로 친다. `|`·`+`는 일부러 뺀다(코드의 `a || b`를 망가뜨리지 않게).
//! - 세로줄 개수가 같고 **벽 자리가 설명 가능한 범위**(앞의 전각 수 + 1)인 줄끼리 묶고, k번째 벽이 설 칸을 함께 정한다.
//! - 큰 묶음부터 칸을 정하고, 작은 묶음은 같은 그림(줄 범위 겹침) 안 코앞(2칸) 칸으로 **넓히는 쪽으로만** 붙는다.
//! - 이미 한자리에 선 벽은 옮기지 않는다. 글자를 잘라 내지 않는다(넓은 칸은 뒤를 민다).
//! - 가로줄 한가운데 삼거리(`┬`)는 벽이 아니라 이어짐 자리 — 혼자 남은 줄만 빼고 다시 세고, 원래 칸에 도로 세운다.
//! - 나란한 칸(칸반)은 칸마다 따로 맞춘 뒤 합친다. 둘러싼 틀은 구역(왼쪽 끝이 같은 칸)마다 안쪽부터 닫는 테두리를 모은다.
//! - 옆벽만 있는 상자는 위아래가 비어 있을 때만 뚜껑을 그어 닫는다(그림에 매인 쪽이 있으면 닫지 않는다). 멱등.
//!
//! 원본과 같은지는 Delphi 로 돌린 정답표(`oracle/`)로 시험한다. **원본과 다른 곳**(2026-11-12, 원본이 못 맞추는 꼴):
//! 아래로 내려가는 삼거리가 한 토막에 여럿이면 모두 원래 칸에 되세우고 벽은 그 뒤에 서며(원본은 마지막 하나만),
//! 틀의 뚜껑 판정은 모서리 바로 앞 삼거리(`┬┘`)도 이어짐으로 본다 — [`split_skipping_junctions`]·[`lid_walls`].

use crate::width::{char_width, display_width, is_wide};

const BORDER: &str = "│┃║╎╏┆┇┊┋┌┐└┘├┤┬┴┼┏┓┗┛┣┫┳┻╋╔╗╚╝╠╣╦╩╬╭╮╯╰";
const PLAIN_VERTICAL: &str = "│┃║╎╏┆┇┊┋";
const TOP_RIGHT: &str = "┐┓╗╮";
const BOTTOM_RIGHT: &str = "┘┛╝╯";
const RIGHT_EDGE: &str = "│┃║╎╏┆┇┊┋┐┘┤┓┛┫╗╝╣╮╯";
const RULE: &str = "─━═╌╍┄┅┈┉";
const JUNCTION: &str = "┬┴┼┳┻╋╦╩╬";
const LANE_SNAP: usize = 2;

fn is_border(c: char) -> bool {
    BORDER.contains(c)
}
fn is_rule(c: char) -> bool {
    RULE.contains(c)
}

/// 가로줄 한가운데에 앉은 삼거리 — 벽이 아니라 아래(위)로 이어지는 자리. `col` 은 원래 서 있던 화면 칸.
#[derive(Clone, Copy)]
struct Junction {
    ch: char,
    col: usize,
}

struct Lane {
    col: usize,
    first: usize,
    last: usize,
}

/// 테두리에서 토막 낸다. 토막은 테두리보다 하나 많다.
fn split_by_borders(line: &str) -> (Vec<String>, Vec<char>) {
    let mut segs = Vec::new();
    let mut brd = Vec::new();
    let mut seg = String::new();
    for c in line.chars() {
        if is_border(c) {
            segs.push(std::mem::take(&mut seg));
            brd.push(c);
        } else {
            seg.push(c);
        }
    }
    segs.push(seg);
    (segs, brd)
}

fn is_embedded_junction(chars: &[char], i: usize) -> bool {
    i > 0 && i + 1 < chars.len() && JUNCTION.contains(chars[i]) && is_rule(chars[i - 1]) && is_rule(chars[i + 1])
}

/// 이어짐 자리를 벽으로 세지 않고 토막 낸다 — 토막마다 그 안의 이어짐 자리를 **모두** 적어 둔다.
/// ★원본과 다름: 원본 `TSCJunction` 은 토막마다 **하나**(마지막 것)만 기억해, `└──┬──┬──┬──┘` 처럼 아래로 내려가는 선이
/// 여럿인 테두리를 다시 세울 때 마지막 하나만 남고 나머지가 가로줄로 지워졌다(docs/02 3절 그림, 2026-11-12 사용자 신고).
fn split_skipping_junctions(line: &str) -> (Vec<String>, Vec<char>, Vec<Vec<Junction>>) {
    let chars: Vec<char> = line.chars().collect();
    let (mut segs, mut brd, mut juns) = (Vec::new(), Vec::new(), Vec::new());
    let mut seg = String::new();
    let mut col = 0;
    let mut jun: Vec<Junction> = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        let is_j = is_embedded_junction(&chars, i);
        if is_border(c) && !is_j {
            segs.push(std::mem::take(&mut seg));
            brd.push(c);
            juns.push(std::mem::take(&mut jun));
        } else {
            if is_j {
                jun.push(Junction { ch: c, col });
            }
            seg.push(c);
        }
        col += char_width(c);
    }
    segs.push(seg);
    juns.push(jun);
    (segs, brd, juns)
}

fn fill_char_of(body: &str) -> char {
    match body.chars().last() {
        Some(c) if is_rule(c) => c,
        _ => ' ',
    }
}

fn trim_fill(body: &str) -> String {
    let f = fill_char_of(body);
    body.trim_end_matches(f).to_string()
}

fn segment_need(seg: &str, first: bool) -> usize {
    if first {
        return display_width(seg);
    }
    if fill_char_of(seg) != ' ' {
        return display_width(&trim_fill(seg));
    }
    let core = trim_fill(seg);
    if core.is_empty() {
        return display_width(seg);
    }
    display_width(&core) + 1
}

fn border_col_of(segs: &[String], k: usize) -> usize {
    k + segs[..=k].iter().map(|s| display_width(s)).sum::<usize>()
}

fn wide_count_before(segs: &[String], k: usize) -> usize {
    segs[..=k].iter().map(|s| s.chars().filter(|&c| is_wide(c)).count()).sum()
}

fn same_walls(a: &[String], b: &[String], count: usize) -> bool {
    (0..count).all(|k| {
        let gap = border_col_of(a, k).abs_diff(border_col_of(b, k));
        let slack = wide_count_before(a, k).max(wide_count_before(b, k));
        gap <= slack + 1
    })
}

fn border_columns(line: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut col = 0;
    for c in line.chars() {
        if is_border(c) {
            out.push(col);
        }
        col += char_width(c);
    }
    out
}

fn is_frame_line(line: &str) -> bool {
    let (segs, brd) = split_by_borders(line);
    brd.len() >= 2 && RIGHT_EDGE.contains(*brd.last().unwrap_or(&' ')) && segs.last().is_some_and(|s| s.trim().is_empty())
}

fn split_frame(line: &str) -> (String, String, char) {
    let (segs, brd) = split_by_borders(line);
    let head = format!("{}{}", segs[0], brd[0]);
    let tail = brd[brd.len() - 1];
    let mut inner = segs[1].clone();
    for k in 1..brd.len() - 1 {
        inner.push(brd[k]);
        inner.push_str(&segs[k + 1]);
    }
    (head, inner, tail)
}

/// 뚜껑 줄의 벽(이어짐 자리를 뺀 테두리). [`split_skipping_junctions`] 와 같되, 오른쪽 모서리 **바로 앞**의 삼거리
/// (`──┬┐`·`──┬┘`)도 이어짐 자리로 본다.
/// ★원본과 다름: 원본은 양옆이 모두 가로줄일 때만 이어짐 자리로 봐서, 상자를 좁힐 때 삼거리가 모서리에 붙은 아래 테두리가
/// 「벽 셋」으로 읽혀 틀(바깥 테두리) 맞추기가 통째로 꺼졌다 — 가운데 세로선이 든 줄만 따로 서 있던 까닭(docs/02 3절 그림).
fn lid_walls(line: &str) -> Vec<char> {
    let chars: Vec<char> = line.chars().collect();
    let corner = |c: char| TOP_RIGHT.contains(c) || BOTTOM_RIGHT.contains(c);
    (0..chars.len())
        .filter(|&i| {
            let c = chars[i];
            let joint = i > 0
                && i + 1 < chars.len()
                && JUNCTION.contains(c)
                && is_rule(chars[i - 1])
                && (is_rule(chars[i + 1]) || corner(chars[i + 1]));
            is_border(c) && !joint
        })
        .map(|i| chars[i])
        .collect()
}

/// 틀 안쪽의 채움 문자: [`fill_char_of`] 와 같되, 가로줄 + 삼거리로 끝나면(`──┬`) 그 가로줄로 채운다(삼거리는 털지 않는다).
fn frame_fill_of(inner: &str) -> char {
    let mut it = inner.chars().rev();
    match (it.next(), it.next()) {
        (Some(j), Some(r)) if JUNCTION.contains(j) && is_rule(r) => r,
        _ => fill_char_of(inner),
    }
}

fn align_frames(lines: &mut [String], depth: usize) {
    if depth >= 4 {
        return;
    }
    let count = lines.len();
    let mut i = 0;
    while i < count {
        let cols = border_columns(&lines[i]);
        if cols.is_empty() {
            i += 1;
            continue;
        }
        let anchor = cols[0];
        let mut end = i;
        let mut scan = i + 1;
        while scan < count {
            let next = border_columns(&lines[scan]);
            if next.is_empty() {
                if !lines[scan].trim().is_empty() {
                    break;
                }
            } else {
                if next[0] != anchor {
                    break;
                }
                end = scan;
            }
            scan += 1;
        }
        let mut members = Vec::new();
        let mut outsiders = 0;
        for j in i..=end {
            if is_frame_line(&lines[j]) {
                members.push(j);
            } else if !border_columns(&lines[j]).is_empty() {
                outsiders += 1;
            }
        }
        let mut framed = false;
        if members.len() >= 3 && outsiders == 0 {
            let tb = lid_walls(&lines[members[0]]);
            let bb = lid_walls(&lines[*members.last().unwrap_or(&0)]);
            framed = tb.len() == 2
                && bb.len() == 2
                && TOP_RIGHT.contains(tb[tb.len() - 1])
                && BOTTOM_RIGHT.contains(bb[bb.len() - 1]);
        }
        if framed {
            let mut heads = Vec::new();
            let mut inner = Vec::new();
            let mut tails = Vec::new();
            for &m in &members {
                let (h, n, t) = split_frame(&lines[m]);
                heads.push(h);
                inner.push(n);
                tails.push(t);
            }
            align_frames(&mut inner, depth + 1);
            let mut fills = Vec::new();
            let mut right = 0;
            for m in 0..members.len() {
                let f = frame_fill_of(&inner[m]);
                fills.push(f);
                inner[m] = inner[m].trim_end_matches(f).to_string();
                let mut want = display_width(&heads[m]) + display_width(&inner[m]);
                if f == ' ' && !inner[m].is_empty() {
                    want += 1;
                }
                right = right.max(want);
            }
            for (m, &idx) in members.iter().enumerate() {
                let pad = right.saturating_sub(display_width(&heads[m]) + display_width(&inner[m]));
                lines[idx] = format!("{}{}{}{}", heads[m], inner[m], fills[m].to_string().repeat(pad), tails[m]);
            }
        }
        i = end + 1;
    }
}

fn is_box_body_line(line: &str) -> Option<Vec<usize>> {
    let (segs, brd) = split_by_borders(line);
    if brd.len() < 2 || !segs[0].trim().is_empty() || !brd.iter().all(|&c| PLAIN_VERTICAL.contains(c)) {
        return None;
    }
    Some(border_columns(line))
}

fn is_anchored_by(line: &str, first: usize, last: usize) -> bool {
    border_columns(line).iter().filter(|&&c| c == first || c == last).count() >= 2
}

fn is_rule_line(line: &str) -> bool {
    let mut any = false;
    for c in line.chars() {
        if c == ' ' {
            continue;
        }
        if !is_border(c) && !is_rule(c) {
            return false;
        }
        any = true;
    }
    any
}

fn is_held_by_picture(line: &str, first: usize, last: usize) -> bool {
    !line.trim().is_empty() && !is_rule_line(line) && is_anchored_by(line, first, last)
}

fn make_rule_line(cols: &[usize], box_of: &[usize], want: &[bool], top: bool, style: &[char; 7]) -> String {
    let base = if top { 0 } else { 3 };
    let mut out = " ".repeat(cols[0]);
    for k in 0..cols.len() {
        let b = box_of[k];
        let start = k == 0 || box_of[k - 1] != b;
        let end = k == cols.len() - 1 || box_of[k + 1] != b;
        out.push(if !want[b] {
            ' '
        } else if start {
            style[base]
        } else if end {
            style[base + 2]
        } else {
            style[base + 1]
        });
        if k + 1 < cols.len() {
            let span = cols[k + 1] - cols[k] - 1;
            let ch = if box_of[k + 1] != b || !want[b] { ' ' } else { style[6] };
            out.extend(std::iter::repeat_n(ch, span));
        }
    }
    out.trim_end().to_string()
}

fn close_open_boxes(lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let count = lines.len();
    let mut i = 0;
    while i < count {
        let Some(cols) = is_box_body_line(&lines[i]) else {
            out.push(lines[i].clone());
            i += 1;
            continue;
        };
        let mut end = i;
        while end + 1 < count {
            match is_box_body_line(&lines[end + 1]) {
                Some(n) if n == cols => end += 1,
                _ => break,
            }
        }
        let split: Vec<Vec<String>> = (i..=end).map(|j| split_by_borders(&lines[j]).0).collect();
        let mut box_of = vec![0usize; cols.len()];
        let mut bx = 0;
        for k in 0..cols.len() {
            box_of[k] = bx;
            if k < 1 || k + 3 > cols.len() {
                continue;
            }
            if split.iter().all(|s| s[k + 1].trim().is_empty()) {
                bx += 1;
            }
        }
        let first_border = split_by_borders(&lines[i]).1[0];
        let style: [char; 7] = match first_border {
            '┃' => ['┏', '┳', '┓', '┗', '┻', '┛', '━'],
            '║' => ['╔', '╦', '╗', '╚', '╩', '╝', '═'],
            _ => ['┌', '┬', '┐', '└', '┴', '┘', '─'],
        };
        let mut want_top = vec![false; bx + 1];
        let mut want_bottom = vec![false; bx + 1];
        for b in 0..=bx {
            let from = box_of.iter().position(|&x| x == b).unwrap_or(0);
            let to = box_of.iter().rposition(|&x| x == b).unwrap_or(0);
            let has_content = split.iter().any(|s| (from..to).any(|k| !s[k + 1].trim().is_empty()));
            let (fc, lc) = (cols[from], cols[to]);
            let in_picture = (i > 0 && is_held_by_picture(&lines[i - 1], fc, lc))
                || (end + 1 < count && is_held_by_picture(&lines[end + 1], fc, lc));
            want_top[b] = has_content
                && !in_picture
                && (i == 0 || lines[i - 1].trim().is_empty())
                && (i == 0 || !is_anchored_by(&lines[i - 1], fc, lc));
            want_bottom[b] = has_content
                && !in_picture
                && (end + 1 == count || lines[end + 1].trim().is_empty())
                && (end + 1 == count || !is_anchored_by(&lines[end + 1], fc, lc));
        }
        if want_top.iter().any(|&w| w) {
            out.push(make_rule_line(&cols, &box_of, &want_top, true, &style));
        }
        out.extend(lines[i..=end].iter().cloned());
        if want_bottom.iter().any(|&w| w) {
            out.push(make_rule_line(&cols, &box_of, &want_bottom, false, &style));
        }
        i = end + 1;
    }
    out
}

fn align_plain(lines: &[String]) -> Vec<String> {
    let mut result = lines.to_vec();
    let n = lines.len();
    if n == 0 {
        return result;
    }
    let mut segs: Vec<Vec<String>> = Vec::with_capacity(n);
    let mut brds: Vec<Vec<char>> = Vec::with_capacity(n);
    let mut juns: Vec<Vec<Vec<Junction>>> = Vec::with_capacity(n);
    let mut keys: Vec<Option<usize>> = Vec::with_capacity(n);
    for l in lines {
        let (s, b) = split_by_borders(l);
        juns.push(vec![Vec::new(); s.len()]);
        keys.push((!b.is_empty()).then_some(b.len()));
        segs.push(s);
        brds.push(b);
    }
    for i in 0..n {
        let Some(key) = keys[i] else { continue };
        if (0..n).any(|j| j != i && keys[j] == Some(key)) {
            continue;
        }
        let (s2, b2, j2) = split_skipping_junctions(&lines[i]);
        if b2.len() == brds[i].len() || b2.len() < 2 {
            continue;
        }
        if (0..n).any(|j| j != i && keys[j] == Some(b2.len())) {
            keys[i] = Some(b2.len());
            segs[i] = s2;
            brds[i] = b2;
            juns[i] = j2;
        }
    }
    let mut done = vec![false; n];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..n {
        if done[i] || keys[i].is_none() {
            continue;
        }
        let mut members = vec![i];
        for j in i + 1..n {
            if done[j] || keys[j] != keys[i] {
                continue;
            }
            if !same_walls(&segs[i], &segs[j], brds[i].len()) {
                continue;
            }
            members.push(j);
            done[j] = true;
        }
        done[i] = true;
        groups.push(members);
    }
    // 큰 묶음부터(안정 정렬)
    groups.sort_by(|a, b| b.len().cmp(&a.len()));
    let mut lanes: Vec<Lane> = Vec::new();
    for members in &groups {
        let i = members[0];
        let last = *members.last().unwrap_or(&i);
        let bc = brds[i].len();
        let mut target = vec![0usize; bc];
        for k in 0..bc {
            let mut all_rule = k > 0;
            for &idx in members {
                let seg = &segs[idx][k];
                let mut want = segment_need(seg, k == 0);
                if k > 0 {
                    if fill_char_of(seg) == ' ' || !trim_fill(seg).is_empty() {
                        all_rule = false;
                    }
                    want += target[k - 1] + 1;
                    // ★원본과 다름: 아래로 이어지는 삼거리가 원래 칸에 남도록 벽은 그 뒤에 선다(좁히다가 삼거리를 지나치면
                    // 삼거리가 잘려 나가고, 그 줄이 틀 맞추기에서도 빠졌다 — docs/02 3절 그림). 바로 뒤에 붙는 것은 원본과 같다.
                    if let Some(j) = juns[idx][k].last() {
                        want = want.max(j.col + 1);
                    }
                }
                target[k] = target[k].max(want);
            }
            if all_rule {
                for &idx in members {
                    if let Some(&now) = border_columns(&lines[idx]).get(k) {
                        target[k] = target[k].max(now);
                    }
                }
            }
            let common = border_col_of(&segs[members[0]], k);
            if members.iter().all(|&idx| border_col_of(&segs[idx], k) == common) && common > target[k] {
                target[k] = common;
            }
            for lane in &lanes {
                if lane.first > last || i > lane.last {
                    continue;
                }
                if lane.col >= target[k] && lane.col - target[k] <= LANE_SNAP {
                    target[k] = lane.col;
                    break;
                }
            }
            lanes.push(Lane { col: target[k], first: i, last });
        }
        for &idx in members {
            let mut out = String::new();
            let mut col = 0usize;
            for k in 0..bc {
                let mut seg = segs[idx][k].clone();
                let mut fill = ' ';
                if k > 0 {
                    fill = fill_char_of(&seg);
                    seg = trim_fill(&seg);
                }
                let pad = target[k].saturating_sub(col + display_width(&seg));
                let jun = &juns[idx][k];
                let pure_rule = !jun.is_empty() && segs[idx][k].chars().all(|c| is_rule(c) || jun.iter().any(|j| j.ch == c));
                if k > 0 && pure_rule {
                    // 이어짐 자리는 원래 칸에 도로 세운다(앞 것에 밀리면 바로 뒤에)
                    for j in jun {
                        out.extend(std::iter::repeat_n(fill, j.col.saturating_sub(col)));
                        col = col.max(j.col);
                        out.push(j.ch);
                        col += 1;
                    }
                    out.extend(std::iter::repeat_n(fill, target[k].saturating_sub(col)));
                    col = col.max(target[k]);
                    out.push(brds[idx][k]);
                    col += 1;
                    continue;
                }
                out.push_str(&seg);
                out.extend(std::iter::repeat_n(fill, pad));
                out.push(brds[idx][k]);
                col += display_width(&seg) + pad + 1;
            }
            out.push_str(segs[idx][bc].trim_end());
            if out != lines[idx] {
                result[idx] = out;
            }
        }
    }
    align_frames(&mut result, 0);
    result
}

fn is_column_gap(seg: &str, borders_before: usize) -> bool {
    if borders_before < 2 || borders_before % 2 == 1 {
        return false;
    }
    let w = display_width(seg);
    w > 0 && (seg.trim().is_empty() || w <= 2)
}

/// 맨 바깥 칸들로 가른다: (칸들, 틈들, 들여쓰기). 칸이 둘 미만이면 `None`.
fn split_columns(line: &str) -> Option<(Vec<String>, Vec<String>, String)> {
    let (segs, brd) = split_by_borders(line);
    if brd.len() < 2 {
        return None;
    }
    let indent = segs[0].clone();
    let mut parts = Vec::new();
    let mut gaps = Vec::new();
    let mut part = String::new();
    for k in 0..brd.len() {
        part.push(brd[k]);
        if k == brd.len() - 1 {
            break;
        }
        let next = &segs[k + 1];
        if is_column_gap(next, k + 1) {
            parts.push(std::mem::take(&mut part));
            gaps.push(next.clone());
        } else {
            part.push_str(next);
        }
    }
    parts.push(part);
    (parts.len() >= 2).then_some((parts, gaps, indent))
}

fn try_column_align(lines: &[String], depth: usize) -> Option<Vec<String>> {
    let n = lines.len();
    let mut split: Vec<Option<(Vec<String>, Vec<String>, String)>> = Vec::with_capacity(n);
    let mut columns = 0;
    for l in lines {
        let s = split_columns(l);
        match &s {
            None => {
                if !border_columns(l).is_empty() {
                    return None;
                }
            }
            Some((parts, _, _)) => {
                if columns == 0 {
                    columns = parts.len();
                } else if parts.len() != columns {
                    return None;
                }
            }
        }
        split.push(s);
    }
    if columns < 2 {
        return None;
    }
    let mut done: Vec<Vec<String>> = Vec::with_capacity(columns);
    for j in 0..columns {
        let sub: Vec<String> = split.iter().map(|s| s.as_ref().map(|(p, _, _)| p[j].clone()).unwrap_or_default()).collect();
        done.push(align_block(&sub, depth + 1));
    }
    let mut width = vec![0usize; columns];
    let mut gap_w = vec![0usize; columns - 1];
    let mut indent_w = 0;
    for (i, s) in split.iter().enumerate() {
        let Some((_, gaps, indent)) = s else { continue };
        indent_w = indent_w.max(display_width(indent));
        for j in 0..columns {
            width[j] = width[j].max(display_width(&done[j][i]));
        }
        for j in 0..columns - 1 {
            gap_w[j] = gap_w[j].max(display_width(&gaps[j]));
        }
    }
    let mut out = Vec::with_capacity(n);
    for (i, s) in split.iter().enumerate() {
        let Some((_, gaps, _)) = s else {
            out.push(lines[i].trim_end().to_string());
            continue;
        };
        let mut o = " ".repeat(indent_w);
        for j in 0..columns {
            let t = &done[j][i];
            o.push_str(t);
            o.push_str(&" ".repeat(width[j] - display_width(t)));
            if j + 1 < columns {
                o.push_str(&gaps[j]);
                o.push_str(&" ".repeat(gap_w[j] - display_width(&gaps[j])));
            }
        }
        out.push(o.trim_end().to_string());
    }
    Some(out)
}

fn align_block(lines: &[String], depth: usize) -> Vec<String> {
    if depth < 3
        && let Some(r) = try_column_align(lines, depth)
    {
        return r;
    }
    align_plain(lines)
}

/// 박스 표의 세로 테두리를 맞춘다. 바뀌지 않았으면 `None`(줄 수가 늘 수 있다: 뚜껑을 그어 닫으면).
pub fn align_box_table(lines: &[String]) -> Option<Vec<String>> {
    if lines.is_empty() {
        return None;
    }
    let result = close_open_boxes(&align_block(lines, 0));
    (result != lines).then_some(result)
}

/// 박스 표를 맞출 줄 범위: 선택이 여러 줄이면 그 줄들, 아니면 캐럿이 든 울타리 코드 블록 안(울타리 줄 제외, 안쪽 2줄 이상).
pub fn box_range(lines: &[&str], sel_first: usize, sel_last: usize, is_fence: impl Fn(&str) -> bool) -> Option<(usize, usize)> {
    if sel_last > sel_first {
        return (sel_last < lines.len()).then_some((sel_first, sel_last));
    }
    let caret = sel_first;
    if caret >= lines.len() {
        return None;
    }
    let open = (0..=caret).rev().find(|&i| is_fence(lines[i]))?;
    let close = (open + 1..lines.len()).find(|&i| is_fence(lines[i]))?;
    (close - open >= 3).then_some((open + 1, close - 1))
}

/// 맞춘 뒤 캐럿이 설 자리(맞춘 글 `out` 안의 바이트). 원본 `TSCMarkdownSourceEditor.AlignBoxTable` 처럼 **같은 줄 번호·같은 글자
/// 자리**를 지키고, 줄이 짧아졌으면 줄 끝으로 접는다. `line` 은 범위 첫 줄에서 센 줄, `col` 은 그 줄의 글자(코드포인트) 수.
/// 범위 밖이면 `None`(맞춘 글의 머리에 둔다).
pub fn caret_in_aligned(out: &str, line: usize, col: usize) -> Option<usize> {
    let mut at = 0usize;
    for (i, l) in out.split('\n').enumerate() {
        if i == line {
            let byte = l.char_indices().nth(col).map_or(l.len(), |(b, _)| b);
            return Some(at + byte);
        }
        at += l.len() + 1;
    }
    None
}

/// 칸 격자에 안 맞는 기호의 대체 글자(글꼴에 없거나 폭이 한두 칸이 아닌 글자를 같은 뜻의 칸 폭 맞는 글자로).
/// 대체가 없는 글자는 `None`. 변형 선택자(U+FE0F)는 붙어 있던 기호와 함께 지운다.
pub fn symbol_replacement(ch: char) -> Option<&'static str> {
    Some(match ch {
        '✓' | '✔' | '☑' | '✅' => "v",
        '✗' | '✘' | '☒' | '❌' | '✕' | '✖' => "x",
        '▾' | '▼' | '⏷' | '⌄' | '▿' => "v",
        '▴' | '▲' | '⏶' | '⌃' | '▵' => "^",
        '▸' | '▶' | '⏵' | '►' | '▹' => ">",
        '◂' | '◀' | '⏴' | '◄' | '◃' => "<",
        '🚫' | '⛔' => "(x)",
        '⚠' => "!",
        '🔑' | '🗝' => "*",
        '★' | '☆' | '⭐' => "*",
        '\u{FE0F}' | '\u{200D}' => "",
        _ => return None,
    })
}

/// `off_grid(ch)` 가 참인 글자 가운데 대체가 있는 것을 바꾼다. 돌려주는 것: (바꾼 줄들, 바꾼 글자 목록 `(글자, 대체, 횟수)`,
/// 대체가 없어 남은 어긋나는 글자들(중복 없이)). 변형 선택자는 앞 글자가 바뀐 경우에만 지운다.
pub fn replace_off_grid_symbols(lines: &[String], off_grid: impl Fn(char) -> bool) -> (Vec<String>, Vec<(char, &'static str, usize)>, Vec<char>) {
    let mut counts: Vec<(char, &'static str, usize)> = Vec::new();
    let mut left: Vec<char> = Vec::new();
    let out = lines
        .iter()
        .map(|l| {
            let mut s = String::with_capacity(l.len());
            let mut prev_replaced = false;
            for ch in l.chars() {
                if ch == '\u{FE0F}' || ch == '\u{200D}' {
                    // 바뀐 기호에 붙어 있던 변형 선택자만 함께 지운다(혼자 있는 것은 그대로)
                    if !prev_replaced {
                        s.push(ch);
                    }
                    continue;
                }
                match (off_grid(ch), symbol_replacement(ch)) {
                    (true, Some(r)) => {
                        s.push_str(r);
                        prev_replaced = true;
                        match counts.iter_mut().find(|c| c.0 == ch) {
                            Some(c) => c.2 += 1,
                            None => counts.push((ch, r, 1)),
                        }
                        continue;
                    }
                    (true, None) => {
                        if !left.contains(&ch) {
                            left.push(ch);
                        }
                    }
                    _ => {}
                }
                prev_replaced = false;
                s.push(ch);
            }
            s
        })
        .collect();
    (out, counts, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn aligns_hangul_box() {
        let input = v(&["┌──────┐", "│ 한글 │", "│ abc │", "└──────┘"]);
        let out = align_box_table(&input).unwrap_or(input.clone());
        let cols: Vec<_> = out.iter().map(|l| border_columns(l)).collect();
        let right: Vec<_> = cols.iter().map(|c| *c.last().unwrap()).collect();
        assert!(right.iter().all(|&r| r == right[0]), "{out:?}");
        // 멱등
        assert!(align_box_table(&out).is_none(), "{:?}", align_box_table(&out));
    }

    /// 한글·이모지·화살표 기호·체크가 섞인 설정 화면 모양 박스도 오른쪽 테두리가 한 열로 맞는다(사용자 보고 화면).
    #[test]
    fn aligns_settings_panel_with_symbols() {
        let input = v(&[
            "┌────────────────────────────┐",
            "│ YT AI Filter        [ 🔑 ] │",
            "│ 걸러낸 영상 128개          │",
            "├────────────────────────────┤",
            "│ 처리 방식      [숨기기 ▾]  │",
            "│ AI 라벨 채널 자동 차단 [✓] │",
            "│ 카드에 🚫 버튼 표시   [✓]    │",
            "└────────────────────────────┘",
        ]);
        let out = align_box_table(&input).unwrap_or(input.clone());
        let right: Vec<usize> = out.iter().map(|l| display_width(l)).collect();
        assert!(right.iter().all(|&w| w == right[0]), "줄마다 표시 폭이 같다: {right:?}\n{}", out.join("\n"));
        // 멱등
        assert!(align_box_table(&out).is_none(), "{:?}", align_box_table(&out));
    }

    #[test]
    fn replaces_off_grid_symbols_and_reports_the_rest() {
        let input = v(&["│ [✓] 켜짐 ✔️ │", "│ ▾ 메뉴 🚫 ☃ │"]);
        // ✓ ✔ ▾ 🚫 ☃ 가 격자에 안 맞는 글자라고 본다
        let off = |c: char| matches!(c, '✓' | '✔' | '▾' | '🚫' | '☃' | '\u{FE0F}');
        let (out, done, left) = replace_off_grid_symbols(&input, off);
        assert_eq!(out, v(&["│ [v] 켜짐 v │", "│ v 메뉴 (x) ☃ │"]));
        assert_eq!(done.iter().map(|d| d.2).sum::<usize>(), 4);
        assert_eq!(left, vec!['☃']);
        // 글꼴에 있는 글자는 건드리지 않는다
        let (same, none, _) = replace_off_grid_symbols(&input, |_| false);
        assert_eq!(same, input);
        assert!(none.is_empty());
    }

    #[test]
    fn pipes_are_not_borders() {
        let input = v(&["a || b", "c | d"]);
        assert!(align_box_table(&input).is_none());
    }

    #[test]
    fn closes_floating_box() {
        let input = v(&["│ 가 │", "│ b  │"]);
        let out = align_box_table(&input).unwrap();
        assert_eq!(out.len(), 4);
        assert!(out[0].starts_with('┌') && out[3].starts_with('└'), "{out:?}");
        assert!(align_box_table(&out).is_none());
    }

    #[test]
    fn side_by_side_boxes() {
        let input = v(&["┌────┐  ┌────┐", "│ 가나 │  │ ab │", "└────┘  └────┘"]);
        let out = align_box_table(&input).unwrap();
        let cols: Vec<_> = out.iter().map(|l| border_columns(l)).collect();
        assert_eq!(cols[0], cols[1], "{out:?}");
        assert_eq!(cols[1], cols[2], "{out:?}");
        assert!(align_box_table(&out).is_none());
    }

    /// 사용자 보고(2026-11-12): 제목이 든 위 테두리 + 한글·영문·기호가 섞인 몸통(본문에 `|`). 맞춘 뒤 모든 줄의 표시 폭이 같고
    /// 오른쪽 세로선·모서리가 한 열에 선다(칸 단위). 원본 Delphi 결과와 글자까지 같다(`oracle/expected.txt` 첫 사례).
    #[test]
    fn aligns_titled_frame_with_mixed_text() {
        let input = v(&[
            "┌──────── Host (Rust, 단일 바이너리) ────────┐",
            "│ 셸: 메뉴/MDI 탭/권한/로그인 | 화면 레지스트리      │",
            "│ 공통 위젯 (그리드, 조회조건, 코드 도우미)       │",
            "│ 화면 런타임 (.ron 해석, 데이터셋 바인딩)       │",
            "│ 플러그인 런타임 (wasmtime 또는 gpui-shell)   │",
            "│ 서버 통신 / 캐시                         │",
            "└──────────────────────────────────────┘",
        ]);
        let out = align_box_table(&input).unwrap();
        assert_eq!(out.len(), input.len());
        let w: Vec<usize> = out.iter().map(|l| display_width(l)).collect();
        assert!(w.iter().all(|&x| x == w[0]), "표시 폭: {w:?}\n{}", out.join("\n"));
        let right: Vec<usize> = out.iter().map(|l| *border_columns(l).last().unwrap()).collect();
        assert!(right.iter().all(|&c| c == right[0]), "오른쪽 세로선 열: {right:?}");
        // 본문의 `|` 는 테두리가 아니다 — 그대로 남는다
        assert!(out[1].contains("로그인 | 화면"), "{}", out[1]);
        // 제목은 그대로, 위 테두리는 가로줄로만 늘어난다
        assert!(out[0].starts_with("┌──────── Host (Rust, 단일 바이너리) ─") && out[0].ends_with("─┐"), "{}", out[0]);
        assert!(align_box_table(&out).is_none(), "멱등");
    }

    /// 원본 `TextEditor.BoxTable.SCAlignBoxTable` 을 Delphi 13(Win64)으로 돌린 정답표(`oracle/` — `build-oracle.ps1` 로 다시 만든다).
    /// 원본이 못 맞추는 꼴(벽 자리가 설명 범위를 넘는 줄)도 원본 그대로 둔다 — 규칙을 바꾸면 그 규칙으로 맞춰 둔 문서가 함께 틀어진다.
    #[test]
    fn delphi_oracle() {
        fn blocks(text: &str) -> Vec<Vec<String>> {
            let text = text.trim_start_matches('\u{feff}').replace('\r', "");
            let text = text.strip_suffix('\n').unwrap_or(&text).to_string();
            text.split("\n@@@@\n").map(|b| b.split('\n').map(str::to_string).collect()).collect()
        }
        let cases = blocks(include_str!("../oracle/cases.txt"));
        let expected = blocks(include_str!("../oracle/expected.txt"));
        assert_eq!(cases.len(), expected.len());
        // 원본과 다름(일부러): 원본이 못 맞추는 꼴 — 따로 시험한다(`aligns_frame_with_divider_and_drop_lines`)
        let differs = ["실제 문서(docs/02-modularization.md 3절)"];
        for (c, e) in cases.iter().zip(&expected) {
            let (title, input) = (&c[0], &c[1..]);
            assert_eq!(&e[0], title);
            if differs.iter().any(|d| title.starts_with(d)) {
                continue;
            }
            let changed = e[1] == "changed=1";
            let want = &e[2..];
            let got = align_box_table(input);
            assert_eq!(got.is_some(), changed, "{title}: 바뀜 여부");
            let got = got.unwrap_or_else(|| input.to_vec());
            assert_eq!(got, want, "{title}\n--- 우리\n{}\n--- 원본\n{}", got.join("\n"), want.join("\n"));
        }
    }

    /// 사용자가 실제로 맞춘 블록(`docs/02-modularization.md` 3절, 2026-11-12): 본문 한 줄 가운데 괘선 세로선(`로그인 │ 화면`),
    /// 아래 테두리의 아래로 내려가는 삼거리 셋(`└──┬──┬──┬──┘`), 상자 밑의 그림 줄(① ④ ⑤).
    /// ★원본과 다름: 원본은 삼거리를 하나만 기억해 둘을 지우고(`└───…┬┘`), 그 줄이 틀(바깥 테두리) 맞추기에서 빠져
    /// 가운데 세로선이 있는 줄만 58칸, 나머지는 44칸으로 갈렸다(`oracle/expected.txt` 마지막 사례). 지금은 모든 상자 줄의
    /// 오른쪽 세로선·모서리가 한 열에 서고, 삼거리 셋은 원래 칸에 남고, 아래 그림 줄은 그대로다.
    #[test]
    fn aligns_frame_with_divider_and_drop_lines() {
        let input = v(&[
            "┌──────────── Host (Rust, 단일 바이너리) ────────────┐",
            "│ 셸: 메뉴/MDI 탭/권한/로그인 │ 화면 레지스트리          │",
            "│ 공통 위젯 (그리드, 조회조건, 코드 도우미)              │",
            "│ 화면 런타임 (.ron 해석, 데이터셋 바인딩)               │",
            "│ 플러그인 런타임 (wasmtime 또는 gpui-shell)           │",
            "│ 서버 통신 / 캐시                                   │",
            "└──────┬─────────────────┬──────────────────┬──────┘",
            " ① 정적 크레이트        ④ 화면 파일          ⑤ 플러그인",
            " 복잡/고성능 화면        단순 CRUD (80~90%)    화면별 업무 로직",
        ]);
        let out = align_box_table(&input).unwrap_or(input.clone());
        assert_eq!(out.len(), input.len(), "{}", out.join("\n"));
        let right: Vec<usize> = out[..7].iter().map(|l| *border_columns(l).last().unwrap()).collect();
        assert!(right.iter().all(|&c| c == right[0]), "오른쪽 세로선 열: {right:?}\n{}", out.join("\n"));
        assert!(out[..7].iter().all(|l| display_width(l) == right[0] + 1), "{}", out.join("\n"));
        assert!(out[0].ends_with('┐') && out[6].ends_with('┘'), "{}", out.join("\n"));
        // 삼거리 셋이 원래 칸(7·25·44)에
        let jcols: Vec<usize> = border_columns(&out[6]);
        assert_eq!(&jcols[..4], &[0, 7, 25, 44], "{}", out[6]);
        assert!(out[1].contains("로그인 │ 화면 레지스트리"), "{}", out[1]);
        assert_eq!(&out[7..], &input[7..], "아래 그림 줄은 건드리지 않는다");
        assert!(align_box_table(&out).is_none(), "멱등: {:?}", align_box_table(&out));
    }

    /// 아래로 내려가는 삼거리가 여럿인 상자 — 상자가 넓어져도 줄어도 삼거리는 원래 칸에 남는다(원본과 다름: 원본은 마지막 하나만 남긴다).
    #[test]
    fn keeps_every_drop_junction() {
        let input = v(&["┌──────────────┐", "│ 가나다라마바사아자 │", "└──┬────┬────┬─┘", "   │    │    │"]);
        let out = align_box_table(&input).unwrap();
        let b = border_columns(&out[2]);
        assert_eq!(&b[1..4], &[3, 8, 13], "{}", out.join("\n"));
        assert_eq!(border_columns(&out[0]).last(), b.last(), "{}", out.join("\n"));
        assert!(align_box_table(&out).is_none());
    }

    #[test]
    fn caret_keeps_line_and_column() {
        let out = "┌──┐\n│ 가나 │\n└──┘";
        assert_eq!(caret_in_aligned(out, 0, 0), Some(0));
        // 둘째 줄 셋째 글자(`가`) 앞
        assert_eq!(caret_in_aligned(out, 1, 2), Some("┌──┐\n│ ".len()));
        // 줄보다 먼 자리는 줄 끝으로
        assert_eq!(caret_in_aligned(out, 2, 99), Some(out.len()));
        assert_eq!(caret_in_aligned(out, 3, 0), None);
    }

    #[test]
    fn range_prefers_selection_then_fence() {
        let lines = vec!["```", "a", "b", "```"];
        let f = |l: &str| l.starts_with("```");
        assert_eq!(box_range(&lines, 1, 1, f), Some((1, 2)));
        assert_eq!(box_range(&lines, 0, 2, f), Some((0, 2)));
        assert_eq!(box_range(&["x"], 0, 0, f), None);
    }
}
