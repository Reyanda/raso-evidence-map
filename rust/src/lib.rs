//! Zero-dependency pure-Rust core logic ported from `assets/evidence-48_3n1M-.js`.
//!
//! Covers paper filtering, URL validation, HTML escaping, floating-pane layout
//! clamping/snapping/overlap, graph coordinate projection/fitting, cluster
//! counting, circular navigation, and Nutrition RA label/reformulation math.

/// Minimal paper record matching fields consumed by the evidence-map filter.
#[derive(Debug, Clone, PartialEq)]
pub struct PaperNode {
    pub id: String,
    pub scope: String,
    pub work_class: String,
    pub project_family: String,
    pub year: u32,
    pub authors: String,
    pub team_members: String,
    pub title: String,
    pub methods: String,
    pub tools: String,
    pub x: f64,
    pub y: f64,
    pub cluster: i32,
    pub detail_complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    All,
    Research,
    Details,
    Projects,
}

impl Collection {
    pub fn from_code(code: u32) -> Self {
        match code {
            0 => Self::All,
            1 => Self::Research,
            2 => Self::Details,
            3 => Self::Projects,
            _ => Self::Research,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSpec<'a> {
    pub query: &'a str,
    pub collection: Collection,
    pub min_year: u32,
    pub cluster: Option<i32>,
}

const EXCLUDED_SCOPE: &str = "Excluded from confirmed publications";
const UNASSIGNED_WORK_CLASS: &str = "Other team-member research; RASO relationship unassigned";

/// Port of `me(nodes, { query, collection, year, cluster })`.
pub fn filter_nodes<'a>(nodes: &'a [PaperNode], spec: FilterSpec<'_>) -> Vec<&'a PaperNode> {
    let needle = spec.query.trim().to_lowercase();
    nodes
        .iter()
        .filter(|n| {
            if n.scope == EXCLUDED_SCOPE {
                return false;
            }
            if n.year != 0 && n.year < spec.min_year {
                return false;
            }
            if let Some(c) = spec.cluster {
                if n.cluster != c {
                    return false;
                }
            }
            let in_collection = match spec.collection {
                Collection::All => true,
                Collection::Details => n.detail_complete,
                Collection::Projects => !n.project_family.is_empty(),
                Collection::Research => n.work_class != UNASSIGNED_WORK_CLASS,
            };
            if !in_collection {
                return false;
            }
            if needle.is_empty() {
                return true;
            }
            let hay = [
                n.title.as_str(),
                n.authors.as_str(),
                n.team_members.as_str(),
                n.project_family.as_str(),
                n.methods.as_str(),
                n.tools.as_str(),
            ]
            .join(" ")
            .to_lowercase();
            hay.contains(&needle)
        })
        .collect()
}

/// Counts visible papers per cluster id (sorted ascending by cluster id).
pub fn cluster_counts(nodes: &[&PaperNode]) -> Vec<(i32, usize)> {
    let mut counts: Vec<(i32, usize)> = Vec::new();
    for node in nodes {
        if let Some(entry) = counts.iter_mut().find(|(id, _)| *id == node.cluster) {
            entry.1 += 1;
        } else {
            counts.push((node.cluster, 1));
        }
    }
    counts.sort_by_key(|(id, _)| *id);
    counts
}

/// Port of `ge(url)`: accepts only `http://` or `https://` URLs with non-empty host.
pub fn is_safe_url(raw: &str) -> bool {
    let s = raw.trim();
    let rest = if let Some(r) = s.strip_prefix("https://") {
        r
    } else if let Some(r) = s.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && !host.contains(char::is_whitespace)
}

/// Port of `y(s)`: HTML entity escaping for `& < > " '`.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Axis-aligned pane rectangle used by clamping, snapping, and overlap detection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Port of `_e(x, y, w, h, vw, vh)`: clamps floating pane into viewport bounds.
pub fn clamp_pane(x: f64, y: f64, w: f64, h: f64, vw: f64, vh: f64) -> Rect {
    let cw = w.min((vw - 16.0).max(0.0));
    let ch = h.min((vh - 86.0).max(0.0));
    let max_x = (vw - cw - 8.0).max(8.0);
    let max_y = (vh - 48.0).max(70.0);
    Rect {
        x: x.clamp(8.0, max_x),
        y: y.clamp(70.0, max_y),
        w: cw,
        h: ch,
    }
}

/// Port of `$e(rect, vw, vh, grid)`: snaps pane origin to grid and clamps inside viewport.
pub fn snap_pane(rect: Rect, vw: f64, vh: f64, grid: f64) -> Rect {
    let g = if grid > 0.0 { grid } else { 16.0 };
    let cw = rect.w.min((vw - 16.0).max(0.0));
    let ch = rect.h.min((vh - 86.0).max(0.0));
    let max_x = (vw - cw - 8.0).max(8.0);
    let max_y = (vh - ch - 8.0).max(78.0);
    let sx = (rect.x / g).round() * g;
    let sy = (rect.y / g).round() * g;
    Rect {
        x: sx.clamp(8.0, max_x),
        y: sy.clamp(78.0, max_y),
        w: cw,
        h: ch,
    }
}

/// Port of `Xe(a, b)`: intersection area divided by `max(1, min(area_a, area_b))`.
pub fn overlap_ratio(a: Rect, b: Rect) -> f64 {
    let ix = ((a.x + a.w).min(b.x + b.w) - a.x.max(b.x)).max(0.0);
    let iy = ((a.y + a.h).min(b.y + b.h) - a.y.max(b.y)).max(0.0);
    let inter = ix * iy;
    let denom = (a.w * a.h).min(b.w * b.h).max(1.0);
    inter / denom
}

/// Port of `We(list, current_id, dir)`: circular previous/next navigation.
pub fn step_index(len: usize, current: Option<usize>, dir: i32) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match current {
        None => {
            if dir < 0 {
                Some(len - 1)
            } else {
                Some(0)
            }
        }
        Some(idx) if idx >= len => {
            if dir < 0 {
                Some(len - 1)
            } else {
                Some(0)
            }
        }
        Some(idx) => {
            let delta = if dir < 0 { len - 1 } else { 1 };
            Some((idx + delta) % len)
        }
    }
}

/// Port of `$(point)`: projects map coordinates to screen coordinates.
pub fn project_point(x: f64, y: f64, scale: f64, ox: f64, oy: f64) -> (f64, f64) {
    (x * scale + ox, y * scale + oy)
}

/// Port of `D()`: computes `(scale, ox, oy)` to fit a bounding box inside a pane.
pub fn fit_transform(
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    pane: Rect,
) -> (f64, f64, f64) {
    let left = pane.x + 25.0;
    let right = pane.x + pane.w - 25.0;
    let top = pane.y + 65.0;
    let bottom = pane.y + pane.h - 25.0;
    let dx = (max_x - min_x).max(0.7);
    let dy = (max_y - min_y).max(0.7);
    let sx = (right - left) / dx;
    let sy = (bottom - top) / dy;
    let scale = (sx.min(sy) * 0.84).clamp(20.0, 200.0);
    let ox = (left + right) * 0.5 - (min_x + max_x) * 0.5 * scale;
    let oy = (top + bottom) * 0.5 - (min_y + max_y) * 0.5 * scale;
    (scale, ox, oy)
}

/// Converts sodium (mg/100g) to salt equivalent (g/100g) using the UK factor 2.5.
pub fn sodium_mg_to_salt_g(sodium_mg: f64) -> f64 {
    (sodium_mg / 1000.0) * 2.5
}

/// Salt per portion given concentration (g/100g) and portion mass (g).
pub fn salt_per_portion_g(salt_g_per_100g: f64, portion_g: f64) -> f64 {
    salt_g_per_100g * (portion_g / 100.0)
}

/// Strictly exceeds threshold (equality is NOT exceedance, per label audit guidance).
pub fn exceeds_threshold(value: f64, threshold: f64) -> bool {
    value > threshold
}

/// Percentage change from `before_mean` to `after_mean` (`None` if `before_mean == 0`).
pub fn percent_change(before_mean: f64, after_mean: f64) -> Option<f64> {
    if before_mean == 0.0 {
        return None;
    }
    Some(((after_mean - before_mean) / before_mean) * 100.0)
}

// ---------------------------------------------------------------------------
// C ABI / WASM exports
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn raso_overlap_ratio(
    ax: f64,
    ay: f64,
    aw: f64,
    ah: f64,
    bx: f64,
    by: f64,
    bw: f64,
    bh: f64,
) -> f64 {
    overlap_ratio(
        Rect {
            x: ax,
            y: ay,
            w: aw,
            h: ah,
        },
        Rect {
            x: bx,
            y: by,
            w: bw,
            h: bh,
        },
    )
}

#[no_mangle]
pub extern "C" fn raso_clamp_pane_x(x: f64, y: f64, w: f64, h: f64, vw: f64, vh: f64) -> f64 {
    clamp_pane(x, y, w, h, vw, vh).x
}

#[no_mangle]
pub extern "C" fn raso_clamp_pane_y(x: f64, y: f64, w: f64, h: f64, vw: f64, vh: f64) -> f64 {
    clamp_pane(x, y, w, h, vw, vh).y
}

#[no_mangle]
pub extern "C" fn raso_snap_pane_x(x: f64, y: f64, w: f64, h: f64, vw: f64, vh: f64, grid: f64) -> f64 {
    snap_pane(Rect { x, y, w, h }, vw, vh, grid).x
}

#[no_mangle]
pub extern "C" fn raso_snap_pane_y(x: f64, y: f64, w: f64, h: f64, vw: f64, vh: f64, grid: f64) -> f64 {
    snap_pane(Rect { x, y, w, h }, vw, vh, grid).y
}

#[no_mangle]
pub extern "C" fn raso_step_index(len: u32, current: i32, dir: i32) -> i32 {
    let cur = if current < 0 {
        None
    } else {
        Some(current as usize)
    };
    match step_index(len as usize, cur, dir) {
        Some(idx) => idx as i32,
        None => -1,
    }
}

#[no_mangle]
pub extern "C" fn raso_project_x(x: f64, scale: f64, ox: f64) -> f64 {
    project_point(x, 0.0, scale, ox, 0.0).0
}

#[no_mangle]
pub extern "C" fn raso_fit_scale(
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    pane_x: f64,
    pane_y: f64,
    pane_w: f64,
    pane_h: f64,
) -> f64 {
    fit_transform(
        min_x,
        max_x,
        min_y,
        max_y,
        Rect {
            x: pane_x,
            y: pane_y,
            w: pane_w,
            h: pane_h,
        },
    )
    .0
}

#[no_mangle]
pub extern "C" fn raso_sodium_mg_to_salt_g(sodium_mg: f64) -> f64 {
    sodium_mg_to_salt_g(sodium_mg)
}

#[no_mangle]
pub extern "C" fn raso_salt_per_portion_g(salt_g_per_100g: f64, portion_g: f64) -> f64 {
    salt_per_portion_g(salt_g_per_100g, portion_g)
}

#[no_mangle]
pub extern "C" fn raso_exceeds_threshold(value: f64, threshold: f64) -> u32 {
    if exceeds_threshold(value, threshold) {
        1
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn raso_percent_change(before_mean: f64, after_mean: f64) -> f64 {
    percent_change(before_mean, after_mean).unwrap_or(f64::NAN)
}

/// Validates a UTF-8 URL slice stored in WASM linear memory (returns 1 if safe http/https URL).
///
/// # Safety
/// Caller must ensure `ptr` is valid for reads of `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn raso_is_safe_url(ptr: *const u8, len: u32) -> u32 {
    if ptr.is_null() {
        return 0;
    }
    let slice = core::slice::from_raw_parts(ptr, len as usize);
    match core::str::from_utf8(slice) {
        Ok(s) if is_safe_url(s) => 1,
        _ => 0,
    }
}

/// Allocates `size` bytes for host-to-WASM string passing.
#[no_mangle]
pub extern "C" fn raso_alloc(size: u32) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(size as usize);
    let ptr = buf.as_mut_ptr();
    core::mem::forget(buf);
    ptr
}

/// Frees memory previously allocated by `raso_alloc`.
///
/// # Safety
/// Caller must pass the exact `ptr` and `size` returned by `raso_alloc`.
#[no_mangle]
pub unsafe extern "C" fn raso_dealloc(ptr: *mut u8, size: u32) {
    if !ptr.is_null() {
        let _ = Vec::from_raw_parts(ptr, 0, size as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_nodes() -> Vec<PaperNode> {
        vec![
            PaperNode {
                id: "RASO0001".into(),
                scope: "Team-member catalogue".into(),
                work_class: "Biological measurement and population surveillance".into(),
                project_family: "".into(),
                year: 2025,
                authors: "Song J, He FJ".into(),
                team_members: "Feng He".into(),
                title: "Formulas to estimate dietary sodium intake from spot urine".into(),
                methods: "Cox models".into(),
                tools: "UK Biobank".into(),
                x: -1.48,
                y: -0.32,
                cluster: 2,
                detail_complete: true,
            },
            PaperNode {
                id: "RASO0002".into(),
                scope: "Team-member catalogue".into(),
                work_class: "Biological measurement and population surveillance".into(),
                project_family: "SINC".into(),
                year: 2025,
                authors: "Barakat NA, Hashem KM".into(),
                team_members: "Kawther Hashem".into(),
                title: "Reformulation of children's breakfast cereals".into(),
                methods: "Repeated cross-sectional".into(),
                tools: "Product database".into(),
                x: -1.53,
                y: -0.44,
                cluster: 0,
                detail_complete: false,
            },
            PaperNode {
                id: "RASO9999".into(),
                scope: "Excluded from confirmed publications".into(),
                work_class: "Biological measurement and population surveillance".into(),
                project_family: "".into(),
                year: 2024,
                authors: "Excluded Author".into(),
                team_members: "".into(),
                title: "Excluded paper".into(),
                methods: "".into(),
                tools: "".into(),
                x: 0.0,
                y: 0.0,
                cluster: 0,
                detail_complete: true,
            },
            PaperNode {
                id: "RASO0099".into(),
                scope: "Team-member catalogue".into(),
                work_class: "Other team-member research; RASO relationship unassigned".into(),
                project_family: "".into(),
                year: 2018,
                authors: "Other Author".into(),
                team_members: "".into(),
                title: "Unassigned work".into(),
                methods: "".into(),
                tools: "".into(),
                x: 1.0,
                y: 1.0,
                cluster: 2,
                detail_complete: true,
            },
        ]
    }

    #[test]
    fn filter_excludes_and_respects_collections() {
        let nodes = sample_nodes();
        let research = filter_nodes(
            &nodes,
            FilterSpec {
                query: "",
                collection: Collection::Research,
                min_year: 1960,
                cluster: None,
            },
        );
        assert_eq!(research.len(), 2);

        let all = filter_nodes(
            &nodes,
            FilterSpec {
                query: "",
                collection: Collection::All,
                min_year: 1960,
                cluster: None,
            },
        );
        assert_eq!(all.len(), 3);

        let details = filter_nodes(
            &nodes,
            FilterSpec {
                query: "",
                collection: Collection::Details,
                min_year: 1960,
                cluster: None,
            },
        );
        assert_eq!(details.len(), 2);

        let projects = filter_nodes(
            &nodes,
            FilterSpec {
                query: "",
                collection: Collection::Projects,
                min_year: 1960,
                cluster: None,
            },
        );
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].id, "RASO0002");
    }

    #[test]
    fn filter_query_year_and_cluster() {
        let nodes = sample_nodes();
        let q = filter_nodes(
            &nodes,
            FilterSpec {
                query: "BIOBANK",
                collection: Collection::Research,
                min_year: 2020,
                cluster: Some(2),
            },
        );
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].id, "RASO0001");

        let counts = cluster_counts(&filter_nodes(
            &nodes,
            FilterSpec {
                query: "",
                collection: Collection::All,
                min_year: 1960,
                cluster: None,
            },
        ));
        assert_eq!(counts, vec![(0, 1), (2, 2)]);
    }

    #[test]
    fn safe_url_validation() {
        assert!(is_safe_url("https://doi.org/10.1097/hjh.0000000000003959"));
        assert!(is_safe_url("http://example.org/path?a=1"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url("data:text/html,<script>"));
        assert!(!is_safe_url("https://"));
        assert!(!is_safe_url("not a url"));
    }

    #[test]
    fn html_escaping() {
        assert_eq!(
            escape_html(r#"<a href="x">&'test'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;test&#39;&lt;/a&gt;"
        );
    }

    #[test]
    fn pane_clamp_snap_and_overlap() {
        let clamped = clamp_pane(-20.0, 10.0, 400.0, 500.0, 1200.0, 800.0);
        assert_eq!(clamped.x, 8.0);
        assert_eq!(clamped.y, 70.0);
        assert_eq!(clamped.w, 400.0);

        let snapped = snap_pane(
            Rect {
                x: 23.0,
                y: 83.0,
                w: 300.0,
                h: 200.0,
            },
            1200.0,
            800.0,
            16.0,
        );
        assert_eq!(snapped.x, 16.0);
        assert_eq!(snapped.y, 80.0);

        let r = overlap_ratio(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            Rect {
                x: 50.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
        );
        assert!((r - 0.5).abs() < 1e-12);
    }

    #[test]
    fn navigation_and_projection() {
        assert_eq!(step_index(0, None, 1), None);
        assert_eq!(step_index(3, None, 1), Some(0));
        assert_eq!(step_index(3, None, -1), Some(2));
        assert_eq!(step_index(3, Some(0), -1), Some(2));
        assert_eq!(step_index(3, Some(2), 1), Some(0));

        let (px, py) = project_point(2.0, -1.0, 85.0, 100.0, 200.0);
        assert!((px - 270.0).abs() < 1e-12);
        assert!((py - 115.0).abs() < 1e-12);

        let (scale, _ox, _oy) = fit_transform(
            -1.0,
            1.0,
            -1.0,
            1.0,
            Rect {
                x: 0.0,
                y: 0.0,
                w: 800.0,
                h: 600.0,
            },
        );
        assert!((20.0..=200.0).contains(&scale));
    }

    #[test]
    fn nutrition_label_audit_math() {
        // Worked example from the app's interview prep:
        // A: 360 mg sodium, 400 g portion -> 0.90 g/100g, 3.60 g/portion (not exceeding 0.90)
        // C: 400 mg sodium, 300 g portion -> 1.00 g/100g, 3.00 g/portion (exceeds 0.90)
        let salt_a = sodium_mg_to_salt_g(360.0);
        assert!((salt_a - 0.90).abs() < 1e-12);
        assert!((salt_per_portion_g(salt_a, 400.0) - 3.60).abs() < 1e-12);
        assert!(!exceeds_threshold(salt_a, 0.90));

        let salt_c = sodium_mg_to_salt_g(400.0);
        assert!((salt_c - 1.00).abs() < 1e-12);
        assert!((salt_per_portion_g(salt_c, 300.0) - 3.00).abs() < 1e-12);
        assert!(exceeds_threshold(salt_c, 0.90));

        // Reformulation example: all-available 8.0 -> 5.6 = -30.0%, matched 7.0 -> 6.5 = -7.142857%
        assert!((percent_change(8.0, 5.6).unwrap() + 30.0).abs() < 1e-9);
        assert!((percent_change(7.0, 6.5).unwrap() + (50.0 / 7.0)).abs() < 1e-9);
        assert!(percent_change(0.0, 5.0).is_none());
    }
}
