//! Drawing.
//!
//! The look is quiet on purpose: no boxes and no background of its own, so the
//! terminal's colours and transparency show through. Every page is one column.
//! Section names sit in a narrow gutter on the left, a thin rule runs down
//! beside them and lights up next to the row under the cursor, and the keys
//! that matter on this page sit along the bottom.

use crate::app::{
    human_bytes, is_video, progress_size, App, Details, FileSortMode, Group, HomeFocus, InputPurpose, Load, Pane,
    PreviewState, SearchPreview, SearchStatus, TorrentRow, View,
};
use crate::history;
use crate::picker;
use crate::playing::{NowPlaying, Stage};
use crate::search::SearchResult;
use crate::stremio::MetaItem;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

/// Ordinary text is left to the terminal's own colour.
const MUTED: Color = Color::Rgb(0x8c, 0x88, 0x82);
const FAINT: Color = Color::Rgb(0x4a, 0x47, 0x44);
const ACCENT: Color = Color::Rgb(0xe8, 0xb0, 0x5a);
const GOOD: Color = Color::Rgb(0x9d, 0xc2, 0x7c);
const BAD: Color = Color::Rgb(0xe0, 0x6c, 0x5c);

/// Columns for the section names in the gutter.
const LABEL_W: u16 = 11;
/// Past this the page stops growing, so what is right-aligned stays in reach.
const MAX_W: u16 = 120;
/// Summaries wrap at this, however wide the page.
const PROSE_W: usize = 96;

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.size();
    if area.width < 44 || area.height < 8 {
        if area.width > 0 && area.height > 0 {
            f.render_widget(Paragraph::new(Span::styled("terminal too small", fg(ACCENT))), area);
        }
        return;
    }

    let x = area.x + 1;
    let width = area.width.saturating_sub(2).min(MAX_W);
    let header = Rect { x, y: area.y, width, height: 1 };
    let footer = Rect { x, y: area.y + area.height - 1, width, height: 1 };
    let body = Rect { x, y: area.y + 2, width, height: area.height.saturating_sub(4) };

    draw_header(f, header, app);

    // Popups float over whatever screen opened them.
    let base = match app.view {
        View::ConfirmQuit => &app.quit_return_view,
        View::AddInput | View::PickFolder => &app.input_return,
        _ => &app.view,
    };
    let page = Page::new(body);
    page.rule(f);
    match base {
        View::Home => draw_home(f, &page, app),
        View::Files => draw_files(f, &page, app),
        View::SearchResults => draw_search_results(f, &page, app),
        View::History => draw_history(f, &page, app),
        View::Discover => draw_discover(f, &page, app),
        View::Details => draw_details(f, &page, app),
        View::Tv => draw_tv(f, &page, app),
        View::Addons => draw_addons(f, &page, app),
        View::Settings => draw_settings(f, &page, app),
        _ => draw_torrents(f, &page, app),
    }

    draw_footer(f, footer, app);

    match app.view {
        View::AddInput => draw_add_popup(f, area, app),
        View::PickFolder => draw_picker_popup(f, area, app),
        View::ConfirmDelete => draw_confirm_popup(f, area, app),
        View::ConfirmQuit => draw_quit_popup(f, area, app),
        _ => {}
    }
    if app.show_help {
        draw_help_popup(f, area);
    }
}

// ---------- pieces ----------

fn fg(c: Color) -> Style {
    Style::default().fg(c)
}

fn muted(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), fg(MUTED))
}

fn plain(s: impl Into<String>) -> Span<'static> {
    Span::raw(s.into())
}

fn bold(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().add_modifier(Modifier::BOLD))
}

fn tinted(s: impl Into<String>, c: Color) -> Span<'static> {
    Span::styled(s.into(), fg(c))
}

/// Where the typing goes.
fn caret() -> Span<'static> {
    tinted("▏", ACCENT)
}

/// Cut to `width` columns, with an ellipsis when something had to go.
fn clip(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        return s.to_string();
    }
    let keep = width.saturating_sub(1);
    format!("{}…", s.chars().take(keep).collect::<String>())
}

/// The last `width` columns of what is being typed, so the caret stays in view.
fn tail(s: &str, width: usize) -> String {
    let n = s.chars().count();
    s.chars().skip(n.saturating_sub(width)).collect()
}

/// Words laid out in lines no wider than `width`.
fn wrap(s: &str, width: usize) -> Vec<String> {
    let width = width.max(10);
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// A thin bar, `width` cells, filled to `frac`.
fn bar(frac: f64, width: usize, done: bool) -> Vec<Span<'static>> {
    let filled = ((frac.clamp(0.0, 1.0)) * width as f64).round() as usize;
    vec![
        tinted("━".repeat(filled), if done { GOOD } else { ACCENT }),
        tinted("─".repeat(width - filled), FAINT),
    ]
}

/// One line of a page.
#[derive(Default)]
struct Row {
    /// The section name in the gutter; empty under the first row of a section.
    label: String,
    line: Line<'static>,
    /// Right-aligned on the same line.
    right: Line<'static>,
    picked: bool,
}

impl Row {
    fn new(line: impl Into<Line<'static>>) -> Self {
        Row { line: line.into(), ..Row::default() }
    }

    fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    fn right(mut self, right: impl Into<Line<'static>>) -> Self {
        self.right = right.into();
        self
    }

    fn picked(mut self, picked: bool) -> Self {
        self.picked = picked;
        self
    }
}

fn blank() -> Row {
    Row::default()
}

/// The gutter, the rule, and the column the rows go in.
struct Page {
    area: Rect,
}

impl Page {
    fn new(area: Rect) -> Self {
        Page { area }
    }

    fn rule_x(&self) -> u16 {
        self.area.x + LABEL_W + 1
    }

    fn body(&self) -> Rect {
        let left = LABEL_W + 4;
        Rect { x: self.area.x + left, width: self.area.width.saturating_sub(left), ..self.area }
    }

    fn width(&self) -> usize {
        self.body().width as usize
    }

    /// The rule, all the way down.
    fn rule(&self, f: &mut Frame) {
        let lines: Vec<Line> = (0..self.area.height).map(|_| Line::from(tinted("│", FAINT))).collect();
        f.render_widget(Paragraph::new(lines), Rect { x: self.rule_x(), width: 1, ..self.area });
    }
}

/// Lays `rows` down the page, scrolled so `focus` is in view. With `lit` the
/// rule beside the picked row lights up and the row turns bold.
fn flow(f: &mut Frame, page: &Page, rows: &[Row], focus: Option<usize>, lit: bool) {
    let h = page.area.height as usize;
    if h == 0 || rows.is_empty() {
        return;
    }
    // A few rows of what comes next stay in view below the cursor.
    let top = match focus {
        Some(i) => {
            let margin = (h / 4).min(4);
            (i + margin + 1).saturating_sub(h).min(rows.len().saturating_sub(h))
        }
        None => 0,
    };
    let body = page.body();
    let shown = &rows[top..rows.len().min(top + h)];
    for (n, row) in shown.iter().enumerate() {
        let y = page.area.y + n as u16;
        let picked = row.picked && lit;

        // The section name. A section scrolled partly off the top keeps it.
        let label = if n == 0 && row.label.is_empty() {
            rows[..top].iter().rev().find(|r| !r.label.is_empty()).map(|r| r.label.clone()).unwrap_or_default()
        } else {
            row.label.clone()
        };
        if !label.is_empty() {
            f.render_widget(
                Paragraph::new(tinted(clip(&label, LABEL_W as usize), if picked { ACCENT } else { MUTED }))
                    .alignment(Alignment::Right),
                Rect { x: page.area.x, y, width: LABEL_W, height: 1 },
            );
        }

        let mark = if picked {
            tinted("┃", ACCENT)
        } else if n == 0 && top > 0 {
            muted("↑")
        } else if n + 1 == shown.len() && top + h < rows.len() {
            muted("↓")
        } else {
            tinted("│", FAINT)
        };
        f.render_widget(Paragraph::new(mark), Rect { x: page.rule_x(), y, width: 1, height: 1 });

        let right_w = row.right.width() as u16;
        if right_w > 0 {
            f.render_widget(
                Paragraph::new(row.right.clone()).alignment(Alignment::Right),
                Rect { y, height: 1, ..body },
            );
        }
        let room = body.width.saturating_sub(if right_w > 0 { right_w + 2 } else { 0 });
        let style = if row.picked { Style::default().add_modifier(Modifier::BOLD) } else { Style::default() };
        f.render_widget(Paragraph::new(row.line.clone()).style(style), Rect { y, height: 1, width: room, ..body });
    }
}

/// A single line where a list would go.
fn note(f: &mut Frame, page: &Page, label: &str, msg: String, color: Color) {
    let rows = [Row::new(tinted(msg, color)).label(label)];
    flow(f, page, &rows, None, false);
}

fn total_speed(rows: &[TorrentRow]) -> f64 {
    rows.iter()
        .filter_map(|r| r.stats.as_ref()?.live.as_ref())
        .map(|l| l.download_speed.mbps)
        .sum()
}

// ---------- header and footer ----------

fn draw_header(f: &mut Frame, area: Rect, app: &App) {
    f.render_widget(Paragraph::new(bold("torflix")), area);

    let right: Vec<Span> = if !*app.engine_up.lock().unwrap() {
        vec![tinted("engine offline", BAD)]
    } else if let Some((clock, color, title)) =
        app.now_playing.snapshot().and_then(|np| playing_clock(&np).map(|(c, col)| (c, col, np.title)))
    {
        vec![muted(format!("{}   ", clip(&title, 48))), tinted(clock.trim_end().to_string(), color)]
    } else {
        let speed = total_speed(&app.rows_snapshot());
        if speed >= 0.05 {
            vec![muted("↓ "), plain(format!("{speed:.1} MiB/s"))]
        } else {
            Vec::new()
        }
    };
    f.render_widget(Paragraph::new(Line::from(right)).alignment(Alignment::Right), area);
}

/// The keys that matter on the screen showing now, most useful first. `?`
/// always comes last and is the one never dropped for room.
fn hints(app: &App) -> Vec<(&'static str, &'static str)> {
    let pane = app.details.as_ref().map(|d| d.pane);
    match app.view {
        View::Home if app.home_focus == HomeFocus::Search && app.search_query.starts_with('/') => {
            vec![("tab", "complete"), ("enter", "run"), ("esc", "clear")]
        }
        View::Home if app.home_focus == HomeFocus::Search => vec![
            ("enter", "search"),
            ("tab", "into the list"),
            ("ctrl+p", "source"),
            ("esc", "back"),
            ("?", "keys"),
        ],
        View::Home => vec![
            ("enter", "open"),
            ("/", "search"),
            (":", "commands"),
            ("tab", "next list"),
            ("d", "download"),
            ("f", "star"),
            ("?", "keys"),
        ],
        View::Discover => vec![
            ("enter", "open"),
            ("d", "download"),
            ("f", "star"),
            ("b", "next list"),
            ("esc", "back"),
            ("?", "keys"),
        ],
        View::Details if pane == Some(Pane::Streams) => vec![
            ("enter", "play"),
            ("d", "download"),
            ("D", "download to"),
            ("t", "torrents"),
            ("esc", "back"),
            ("?", "keys"),
        ],
        View::Details if app.details.as_ref().map_or(false, |d| d.item.is_series()) => vec![
            ("enter", "sources"),
            ("S", "whole season"),
            ("f", "star"),
            ("t", "torrents"),
            ("esc", "back"),
            ("?", "keys"),
        ],
        View::Details => vec![("enter", "sources"), ("f", "star"), ("t", "torrents"), ("esc", "back"), ("?", "keys")],
        View::Tv if app.tv_filter_active => vec![("enter", "keep"), ("esc", "clear")],
        View::Tv if app.tv_manage => vec![("a", "add"), ("x", "remove"), ("esc", "channels")],
        View::Tv => vec![
            ("enter", "play"),
            ("/", "filter"),
            ("a", "add playlist"),
            ("m", "manage"),
            ("r", "reload"),
            ("esc", "home"),
        ],
        View::Addons => vec![("space", "on/off"), ("a", "install"), ("x", "remove"), ("esc", "home")],
        View::Settings => vec![("enter", "change"), ("←", "previous"), ("esc", "home")],
        View::Files => vec![("enter", "play"), ("p", "play all"), ("esc", "back"), ("?", "keys")],
        View::SearchResults if app.search_preview.is_some() => {
            vec![("enter", "stream"), ("d", "download"), ("o", "sort"), ("esc", "close")]
        }
        View::SearchResults if app.search_filter_active => {
            vec![("enter", "keep"), ("ctrl+u", "erase"), ("esc", "clear")]
        }
        View::SearchResults => vec![
            ("enter", "stream"),
            ("f", "files"),
            ("d", "download"),
            ("/", "search"),
            ("ctrl+f", "filter"),
            ("o", "sort"),
            ("esc", "back"),
            ("?", "keys"),
        ],
        View::ConfirmDelete => vec![("y", "keep files"), ("d", "delete files"), ("esc", "cancel")],
        View::Torrents => vec![
            ("enter", "files"),
            ("space", "pause"),
            ("a", "add"),
            ("d", "remove"),
            ("tab", "history"),
            ("esc", "search"),
            ("?", "keys"),
        ],
        View::History => vec![("enter", "stream"), ("d", "download"), ("x", "remove"), ("tab", "home"), ("?", "keys")],
        View::ConfirmQuit => vec![("y", "keep downloading"), ("n", "quit"), ("esc", "cancel")],
        View::AddInput => vec![("enter", "add"), ("esc", "cancel")],
        View::PickFolder => vec![("enter", "open"), ("←", "up"), ("u", "use this"), ("t", "type"), ("esc", "cancel")],
    }
}

fn draw_footer(f: &mut Frame, area: Rect, app: &App) {
    let (status, color) = footer_status(app);
    let mut keys = hints(app);
    let keys_w = |k: &[(&str, &str)]| -> usize {
        k.iter().map(|(a, b)| a.chars().count() + 1 + b.chars().count()).sum::<usize>() + 3 * k.len().saturating_sub(1)
    };
    let status_w = status.chars().count().min(area.width as usize / 2);
    while keys.len() > 1 && keys_w(&keys) + status_w + 3 > area.width as usize {
        keys.remove(keys.len() - 2);
    }
    let mut spans = Vec::new();
    for (i, (key, what)) in keys.iter().enumerate() {
        if i > 0 {
            spans.push(plain("   "));
        }
        spans.push(plain(*key));
        spans.push(muted(format!(" {what}")));
    }
    let used = keys_w(&keys) as u16;
    f.render_widget(Paragraph::new(Line::from(spans)).alignment(Alignment::Right), area);
    let room = area.width.saturating_sub(used + 3) as usize;
    f.render_widget(Paragraph::new(tinted(clip(&status, room), color)), area);
}

/// What the line along the bottom says: how far a play has got, else the
/// latest message.
fn footer_status(app: &App) -> (String, Color) {
    if let Some(np) = app.now_playing.snapshot() {
        let stats = np
            .torrent
            .and_then(|id| app.rows_snapshot().into_iter().find(|r| r.id == id))
            .and_then(|r| r.stats);
        if let Some(loading) = loading_line(&np, stats.as_ref()) {
            return (loading, ACCENT);
        }
        if np.player.stalled {
            if let Some((clock, color)) = playing_clock(&np) {
                return (clock.trim_end().to_string(), color);
            }
        }
    }
    if app.view == View::SearchResults {
        let r = app.search_ratings_line();
        if !r.is_empty() {
            return (r, MUTED);
        }
    }
    status_style(&app.status)
}

/// "⧗ loading 37% · finding peers · 12 peers, 1.2 MiB/s — Inception (2010)",
/// from Enter until the first frame is up; `None` once it is.
fn loading_line(np: &NowPlaying, stats: Option<&crate::rqbit::TorrentStats>) -> Option<String> {
    if np.stage >= Stage::Playing {
        return None;
    }
    let mut parts = vec![format!("⧗ loading {}%", np.percent()), np.stage.label().to_string()];
    if let Some(s) = stats.filter(|_| matches!(np.stage, Stage::Metadata | Stage::Starting)) {
        let peers = s.peers();
        parts.push(format!("{peers} peer{}, {}", if peers == 1 { "" } else { "s" }, s.down_speed()));
    }
    Some(format!("{} — {}", parts.join(" · "), np.title))
}

/// "▶ 12:34 / 2:28:00" while it plays, or what's holding it up.
fn playing_clock(np: &NowPlaying) -> Option<(String, Color)> {
    let clock = crate::app::format_clock;
    let p = &np.player;
    if p.stalled {
        let pct = p.buffer_pct.map(|n| format!(" {n}%")).unwrap_or_default();
        return Some((format!("⧗ buffering{pct} "), ACCENT));
    }
    let pos = clock(p.position? as u64);
    let at = match p.duration {
        Some(d) => format!("{pos} / {}", clock(d as u64)),
        None => pos,
    };
    Some(if p.paused { (format!("❚❚ {at} "), MUTED) } else { (format!("▶ {at} "), GOOD) })
}

fn status_style(status: &str) -> (String, Color) {
    let color = if status.starts_with('✗') {
        BAD
    } else if status.starts_with('✓') || status.starts_with('▶') {
        GOOD
    } else {
        MUTED
    };
    (status.to_string(), color)
}

// ---------- home and lists of titles ----------

fn draw_home(f: &mut Frame, page: &Page, app: &App) {
    let searching = app.home_focus == HomeFocus::Search;
    let q = &app.search_query;
    let width = page.width().saturating_sub(12);
    let input = match (q.is_empty(), searching) {
        (true, true) => Line::from(vec![caret(), muted("type a title")]),
        (true, false) => Line::from(muted("press / to search")),
        (false, true) => Line::from(vec![plain(tail(q, width)), caret()]),
        (false, false) => Line::from(plain(clip(q, width))),
    };
    let mut rows = vec![
        Row::new(input).label("search").right(muted(app.config.search_source.label())),
        blank(),
    ];

    // Slash-command suggestions take the place of the list while typing "/…".
    let suggestions = crate::commands::Command::suggest(q);
    if !suggestions.is_empty() {
        for (i, c) in suggestions.iter().enumerate() {
            rows.push(
                Row::new(vec![tinted(format!("{:<12}", c.name()), ACCENT), muted(c.description())])
                    .label(if i == 0 { "commands" } else { "" }),
            );
        }
        return flow(f, page, &rows, None, false);
    }

    let label = "browse";
    let listing = match &*app.home.lock().unwrap() {
        Load::Ready(v) if v.is_empty() => Err(("nothing to show".to_string(), MUTED)),
        Load::Failed(e) => Err((format!("✗ {e}"), BAD)),
        Load::Idle => Err((String::new(), MUTED)),
        Load::Loading => Err(("loading…".to_string(), MUTED)),
        Load::Ready(_) => Ok(()),
    };
    if let Err((msg, color)) = listing {
        rows.push(Row::new(tinted(msg, color)).label(label));
        return flow(f, page, &rows, None, false);
    }
    let focused = !searching;
    let items = app.home_items();
    let name = if app.home_title.is_empty() { "browse" } else { app.home_title.as_str() };
    rows.push(Row::new(plain(name.to_string())).label(label).right(muted(list_count(app, &app.home, items.len()))));
    let start = rows.len();
    title_rows(app, &mut rows, &items, app.home_selected, focused);
    flow(f, page, &rows, focused.then_some(start + app.home_selected), focused);
}

/// "50 titles", or what's still happening to them.
fn list_count(app: &App, list: &crate::app::TitleList, n: usize) -> String {
    if app.reranking(list) {
        "ranking by Letterboxd…".to_string()
    } else {
        format!("{n} titles")
    }
}

/// A row per title: its name and year, and its Letterboxd rating once known.
fn title_rows(app: &App, rows: &mut Vec<Row>, items: &[MetaItem], selected: usize, focused: bool) {
    // Ratings, and watchlist films' real titles, are fetched for the stretch
    // around the cursor rather than the whole list.
    let near = selected.saturating_sub(40)..selected + 40;
    for (i, item) in items.iter().enumerate() {
        let near = near.contains(&i);
        if near {
            app.resolve_watchlist_item(item);
        }
        let mut line = vec![plain(item.name.clone())];
        let year = item.year_label();
        if !year.is_empty() {
            line.push(muted(format!("  {year}")));
        }
        if app.is_favorite(&item.id) {
            line.push(tinted("  ★", ACCENT));
        }
        let rating = near
            .then(|| app.rating(&item.id))
            .flatten()
            .map(|lb| Line::from(tinted(format!("{:.1}", lb.score), GOOD)))
            .unwrap_or_default();
        rows.push(Row::new(line).right(rating).picked(focused && i == selected));
    }
}

fn draw_discover(f: &mut Frame, page: &Page, app: &App) {
    // A catalog search is titled "catalog — 'dune'"; the gutter says what it is.
    let (label, name) = match app.catalog_title.strip_prefix("catalog — ") {
        Some(q) => ("search".to_string(), q.trim_matches('\'').to_string()),
        None => ("list".to_string(), app.catalog_title.to_lowercase()),
    };
    let items = {
        let catalog = app.catalog.lock().unwrap();
        match &*catalog {
            Load::Ready(items) if !items.is_empty() => items.clone(),
            Load::Ready(_) if app.catalog_title == "favorites" => {
                return note(f, page, &label, "no favorites yet — press f on a title to star it".into(), MUTED);
            }
            Load::Ready(_) => return note(f, page, &label, "nothing found".into(), MUTED),
            Load::Failed(e) => return note(f, page, &label, format!("✗ {e}"), BAD),
            Load::Idle | Load::Loading => return note(f, page, &label, "loading…".into(), MUTED),
        }
    };
    let selected = app.catalog_selected.min(items.len() - 1);
    let mut rows = vec![Row::new(bold(name)).label(label).right(muted(list_count(app, &app.catalog, items.len()))), blank()];
    let start = rows.len();
    title_rows(app, &mut rows, &items, selected, true);
    flow(f, page, &rows, Some(start + selected), true);
}

// ---------- a title ----------

fn draw_details(f: &mut Frame, page: &Page, app: &App) {
    let Some(d) = app.details.as_ref() else { return };
    let series = d.item.is_series();
    let prose = page.width().min(PROSE_W);
    let seasons = app.details_seasons();

    let mut rows = Vec::new();
    let mut name = vec![bold(d.item.name.clone())];
    if app.is_favorite(&d.item.id) {
        name.push(tinted("  ★", ACCENT));
    }
    rows.push(Row::new(name).label(if series { "series" } else { "film" }));
    {
        let meta = d.meta.lock().unwrap();
        match &*meta {
            Load::Ready(m) => {
                let mut facts: Vec<String> = Vec::new();
                let year = m.year_label();
                if !year.is_empty() {
                    facts.push(year);
                }
                let numbered = seasons.iter().filter(|s| s.number > 0).count();
                if numbered > 0 {
                    facts.push(format!("{numbered} season{}", if numbered == 1 { "" } else { "s" }));
                }
                if let Some(rt) = &m.runtime {
                    facts.push(rt.clone());
                }
                if !m.all_genres().is_empty() {
                    facts.push(m.all_genres().iter().take(3).cloned().collect::<Vec<_>>().join(", "));
                }
                let mut line = vec![muted(facts.join(" · "))];
                if let Load::Ready(Some(lb)) = &*d.letterboxd.lock().unwrap() {
                    line.push(muted(if facts.is_empty() { "" } else { " · " }));
                    line.push(tinted(format!("{:.1} on Letterboxd", lb.score), GOOD));
                }
                rows.push(Row::new(line));
                if !m.cast.is_empty() {
                    rows.push(Row::new(muted(format!("with {}", m.cast.iter().take(3).cloned().collect::<Vec<_>>().join(", ")))));
                }
                if let Some(text) = m.description.as_deref().filter(|t| !t.trim().is_empty()) {
                    rows.push(blank());
                    rows.extend(wrap(text, prose).into_iter().map(|l| Row::new(plain(l))));
                }
            }
            Load::Failed(e) => rows.push(Row::new(tinted(format!("✗ {e}"), BAD))),
            Load::Idle | Load::Loading => rows.push(Row::new(muted("loading…"))),
        }
    }
    rows.push(blank());

    let focus = if d.pane == Pane::Streams || !series {
        source_rows(&mut rows, d, &seasons)
    } else {
        let mut focus = None;
        for (si, season) in seasons.iter().enumerate().filter(|(_, s)| !s.episodes.is_empty()) {
            if focus.is_some() || si > 0 {
                rows.push(blank());
            }
            let label = if season.number == 0 { "specials".to_string() } else { format!("season {}", season.number) };
            for (ei, ep) in season.episodes.iter().enumerate() {
                let picked = si == d.season_idx && ei == d.episode_idx;
                if picked {
                    focus = Some(rows.len());
                }
                let title = if ep.title.is_empty() { format!("Episode {}", ep.number) } else { ep.title.clone() };
                rows.push(
                    Row::new(vec![muted(format!("{:>3}  ", ep.number)), plain(title)])
                        .label(if ei == 0 { label.as_str() } else { "" })
                        .picked(picked),
                );
            }
        }
        focus
    };
    flow(f, page, &rows, focus, true);
}

/// The streams found for the film, or for the episode picked. Answers the row
/// the cursor is on.
fn source_rows(rows: &mut Vec<Row>, d: &Details, seasons: &[crate::stremio::Season]) -> Option<usize> {
    if let (true, Some((s, 0))) = (d.item.is_series(), d.streams_for) {
        let name = if s == 0 { "the specials".to_string() } else { format!("season {s}") };
        rows.push(Row::new(vec![plain(format!("S{s:02}")), muted(format!("  {name}, whole — d downloads every episode"))]).label("season"));
        rows.push(blank());
    } else if let (true, Some((s, e))) = (d.item.is_series(), d.streams_for) {
        let title = seasons
            .iter()
            .find(|x| x.number == s)
            .and_then(|x| x.episodes.iter().find(|ep| ep.number == e))
            .map(|ep| ep.title.clone())
            .unwrap_or_default();
        rows.push(Row::new(vec![plain(format!("S{s:02}E{e:02}")), muted(format!("  {title}"))]).label("episode"));
        rows.push(blank());
    }
    let streams = d.streams.lock().unwrap();
    let list = match &*streams {
        Load::Ready((list, _)) if !list.is_empty() => list,
        Load::Ready((_, errors)) if !errors.is_empty() => {
            rows.push(Row::new(muted(format!("no streams — {}", errors.join("; ")))).label("sources"));
            return None;
        }
        Load::Ready(_) => {
            rows.push(Row::new(muted("none found — press t to search the torrents")).label("sources"));
            return None;
        }
        Load::Loading => {
            rows.push(Row::new(muted("finding streams…")).label("sources"));
            return None;
        }
        Load::Failed(e) => {
            rows.push(Row::new(tinted(format!("✗ {e}"), BAD)).label("sources"));
            return None;
        }
        Load::Idle => {
            rows.push(Row::new(muted("pick an episode and press enter")).label("sources"));
            return None;
        }
    };
    let selected = d.stream_selected.min(list.len() - 1);
    let first = rows.len();
    for (i, s) in list.iter().enumerate() {
        let quality = s.quality.clone().unwrap_or_else(|| "—".into());
        let (seeds, seed_color) = match s.seeders {
            Some(n) if n >= 20 => (n.to_string(), GOOD),
            Some(n) if n > 0 => (n.to_string(), ACCENT),
            Some(n) => (n.to_string(), BAD),
            None if s.is_torrent() => ("?".to_string(), MUTED),
            None => ("http".to_string(), MUTED),
        };
        let tags: Vec<String> = [s.codec.clone(), s.languages.clone()].into_iter().flatten().collect();
        let mut line = vec![plain(format!("{quality:<7}")), plain(s.release.clone())];
        if !tags.is_empty() {
            line.push(muted(format!("  {}", tags.join(" · "))));
        }
        let right = Line::from(vec![
            muted(format!("{:>10}", s.size.map(human_bytes).unwrap_or_default())),
            tinted(format!("{seeds:>7}"), seed_color),
            muted(format!("  {:<12}", clip(&s.origin.clone().unwrap_or_else(|| s.addon.clone()), 12))),
        ]);
        rows.push(Row::new(line).label(if i == 0 { "sources" } else { "" }).right(right).picked(i == selected));
    }
    Some(first + selected)
}

// ---------- downloads ----------

fn draw_torrents(f: &mut Frame, page: &Page, app: &App) {
    let all = app.rows_snapshot();
    if all.is_empty() {
        return note(f, page, "downloads", "nothing here yet — press a to add a magnet link".into(), MUTED);
    }
    let selected = app.selected.min(all.len() - 1);
    let watching = app.now_playing.snapshot().and_then(|np| np.torrent);
    let mut rows = Vec::new();
    let mut focus = 0;
    let mut group = None;
    for (i, t) in all.iter().enumerate() {
        let g = t.group();
        let label = if group != Some(g) { g.label() } else { "" };
        if group.is_some() && group != Some(g) {
            rows.push(blank());
        }
        group = Some(g);
        if i == selected {
            focus = rows.len();
        }
        download_rows(&mut rows, t, label, i == selected, watching == Some(t.id));
    }
    flow(f, page, &rows, Some(focus), true);
}

/// A download's line, and when it's the one picked, where it goes and how
/// each of its files is getting on.
fn download_rows(rows: &mut Vec<Row>, t: &TorrentRow, label: &str, picked: bool, watching: bool) {
    let group = t.group();
    let mut line = Vec::new();
    if watching {
        line.push(tinted("▶ ", GOOD));
    }
    line.push(if group == Group::Done && !picked { muted(t.name.clone()) } else { plain(t.name.clone()) });

    let right = match &t.stats {
        Some(s) if group == Group::Done => Line::from(muted(human_bytes(s.total_bytes))),
        Some(s) if group == Group::Failed => {
            Line::from(tinted(clip(s.error.as_deref().unwrap_or("error"), 40), BAD))
        }
        Some(s) => {
            let mut r = bar(s.progress_pct() / 100.0, 16, false);
            r.push(plain(format!("{:>6.0}%", s.progress_pct().floor())));
            let after = match group {
                Group::Paused => "paused".to_string(),
                _ => s.eta().map(|e| format!("{e} left")).unwrap_or_else(|| "—".into()),
            };
            r.push(muted(format!("{after:>14}")));
            Line::from(r)
        }
        None => Line::from(muted("…")),
    };
    rows.push(Row::new(line).label(label).right(right).picked(picked));
    if !picked {
        return;
    }

    let indent = "  ";
    if let Some(d) = &t.details {
        rows.push(Row::new(muted(format!("{indent}{}", crate::config::tilde(std::path::Path::new(&d.output_folder))))));
    }
    if let Some(s) = &t.stats {
        let mut facts = vec![format!("{} downloaded", progress_size(s.progress_bytes, s.total_bytes))];
        if group == Group::Downloading {
            facts.push(s.down_speed());
            let peers = s.peers();
            facts.push(format!("{peers} peer{}", if peers == 1 { "" } else { "s" }));
        }
        rows.push(Row::new(muted(format!("{indent}{}", facts.join(" · ")))));
    }
    let Some(d) = &t.details else { return };
    let progress = t.stats.as_ref().map(|s| s.file_progress.as_slice()).unwrap_or_default();
    // The files being fetched, biggest first: that's the film, then its subtitles.
    let mut files: Vec<(usize, &crate::rqbit::FileDetails)> =
        d.files.iter().enumerate().filter(|(_, f)| f.included).collect();
    if files.len() < 2 {
        return;
    }
    files.sort_by(|a, b| b.1.length.cmp(&a.1.length));
    const MOST: usize = 8;
    for (idx, file) in files.iter().take(MOST) {
        let have = progress.get(*idx).copied().unwrap_or(0);
        let frac = if file.length == 0 { 1.0 } else { have as f64 / file.length as f64 };
        let mut right = bar(frac, 16, frac >= 1.0);
        right.push(muted(format!("{:>6.0}%", (frac * 100.0).floor())));
        right.push(muted(format!("{:>14}", human_bytes(file.length))));
        let name = file.name.rsplit('/').next().unwrap_or(&file.name).to_string();
        let style = if is_video(&file.name) { plain(format!("{indent}{name}")) } else { muted(format!("{indent}{name}")) };
        rows.push(Row::new(style).right(Line::from(right)));
    }
    if files.len() > MOST {
        rows.push(Row::new(muted(format!("{indent}and {} more files", files.len() - MOST))));
    }
}

fn draw_files(f: &mut Frame, page: &Page, app: &App) {
    let mut rows = vec![Row::new(bold(app.files_torrent_name.clone())).label("download"), blank()];
    let first = rows.len();
    let selected = app.file_selected.min(app.files.len().saturating_sub(1));
    for (i, file) in app.files.iter().enumerate() {
        let name = if is_video(&file.name) { plain(file.name.clone()) } else { muted(file.name.clone()) };
        rows.push(
            Row::new(name)
                .label(if i == 0 { "files" } else { "" })
                .right(muted(human_bytes(file.length)))
                .picked(i == selected),
        );
    }
    flow(f, page, &rows, (!app.files.is_empty()).then_some(first + selected), true);
}

// ---------- torrent search ----------

fn draw_search_results(f: &mut Frame, page: &Page, app: &App) {
    let status = app.search.lock().unwrap();
    match &*status {
        SearchStatus::Searching(partial) => {
            let raw = partial.lock().unwrap();
            result_rows(f, page, app, &raw, true, None);
        }
        SearchStatus::Failed(e) => result_rows(f, page, app, &[], false, Some((format!("✗ {e} — esc to try again"), BAD))),
        SearchStatus::Done(raw) if raw.is_empty() => result_rows(f, page, app, raw, false, Some(("no results".into(), MUTED))),
        SearchStatus::Done(raw) => result_rows(f, page, app, raw, false, None),
        SearchStatus::Idle => result_rows(f, page, app, &[], false, None),
    }
}

/// The columns on the right of a result: IMDb rating, size, seeders, site.
fn result_columns(rating: Span<'static>, size: Span<'static>, seeds: Span<'static>, site: Span<'static>) -> Line<'static> {
    Line::from(vec![rating, size, seeds, plain("  "), site])
}

fn result_rows(f: &mut Frame, page: &Page, app: &App, raw: &[SearchResult], searching: bool, msg: Option<(String, Color)>) {
    let filtered = app.filtered_results(raw);
    let mut count = vec![];
    if searching {
        count.push(tinted("searching…  ", ACCENT));
    }
    count.push(muted(if app.search_filter.is_empty() {
        format!("{} results", raw.len())
    } else {
        format!("{} of {}", filtered.len(), raw.len())
    }));
    let mut rows = vec![Row::new(bold(app.search_query.trim().to_string())).label("search").right(count)];

    if app.search_filter_active || !app.search_filter.is_empty() {
        let line = if app.search_filter_active {
            vec![plain(app.search_filter.clone()), caret()]
        } else {
            vec![tinted(app.search_filter.clone(), ACCENT), muted("  ctrl+f to change")]
        };
        rows.push(Row::new(line).label("filter"));
    }
    rows.push(blank());
    if let Some((m, color)) = msg {
        rows.push(Row::new(tinted(m, color)));
        return flow(f, page, &rows, None, false);
    }
    if raw.is_empty() {
        return flow(f, page, &rows, None, false);
    }

    let rated = filtered.iter().any(|r| r.rating.is_some());
    rows.push(
        Row::new(muted(format!("most {} first", app.search_sort.label())))
            .label("torrents")
            .right(result_columns(
                muted(if rated { format!("{:>5}", "imdb") } else { " ".repeat(5) }),
                muted(format!("{:>10}", "size")),
                muted(format!("{:>7}", "seeds")),
                muted(format!("{:<10}", "from")),
            )),
    );

    let selected = app.search_selected.min(filtered.len().saturating_sub(1));
    let mut focus = None;
    for (i, r) in filtered.iter().enumerate() {
        let picked = i == selected;
        if picked {
            focus = Some(rows.len());
        }
        let seed_color = if r.seeders >= 20 { GOOD } else if r.seeders > 0 { ACCENT } else { BAD };
        let right = result_columns(
            tinted(r.rating.map(|v| format!("{v:>5.1}")).unwrap_or_else(|| " ".repeat(5)), GOOD),
            muted(format!("{:>10}", human_bytes(r.size))),
            tinted(format!("{:>7}", r.seeders), seed_color),
            muted(format!("{:<10}", clip(&r.indexer, 10))),
        );
        // With its files open, the cursor is on a file; the result stays bold.
        let open = picked && app.search_preview.is_some();
        let title = if open { bold(r.title.clone()) } else { plain(r.title.clone()) };
        rows.push(Row::new(title).right(right).picked(picked && !open));
        if !picked {
            continue;
        }
        match &app.search_preview {
            // The files open up under the result they belong to.
            Some(preview) => {
                if let Some(at) = preview_rows(&mut rows, preview) {
                    focus = Some(at);
                }
            }
            None => rows.push(Row::new(muted(format!(
                "  {} seeding · {} downloading · found on {} · f for the files",
                r.seeders, r.leechers, r.indexer
            )))),
        }
    }
    flow(f, page, &rows, focus, true);
}

/// The files of the result picked, under it. Answers the row of the file the
/// cursor is on, once there are files.
fn preview_rows(rows: &mut Vec<Row>, preview: &SearchPreview) -> Option<usize> {
    let state = preview.state.lock().unwrap();
    let files = match &*state {
        PreviewState::Loading => {
            rows.push(Row::new(muted("  asking peers for the file list…")).label("files"));
            return None;
        }
        PreviewState::Error(e) => {
            rows.push(Row::new(tinted(format!("  ✗ {e}"), BAD)).label("files"));
            return None;
        }
        PreviewState::Ready(files) => files,
    };
    // Sorted the same way play_from_preview does, so the row picked is the file played.
    let mut sorted: Vec<&(usize, crate::rqbit::FileDetails)> = files.iter().collect();
    match preview.file_sort {
        FileSortMode::Name => sorted.sort_by(|a, b| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())),
        FileSortMode::Size => sorted.sort_by(|a, b| b.1.length.cmp(&a.1.length)),
    }
    let selected = preview.file_selected.min(sorted.len().saturating_sub(1));
    let first = rows.len();
    for (i, (_, file)) in sorted.iter().enumerate() {
        let name = format!("  {}", file.name);
        let name = if is_video(&file.name) { plain(name) } else { muted(name) };
        rows.push(
            Row::new(name)
                .label(if i == 0 { "files" } else { "" })
                .right(muted(human_bytes(file.length)))
                .picked(i == selected),
        );
    }
    let total: u64 = files.iter().map(|(_, f)| f.length).sum();
    let n = files.len();
    let by = match preview.file_sort {
        FileSortMode::Name => "by name",
        FileSortMode::Size => "biggest first",
    };
    rows.push(Row::new(muted(format!("  {n} file{} · {by}", if n == 1 { "" } else { "s" }))).right(muted(human_bytes(total))));
    (!sorted.is_empty()).then_some(first + selected)
}

// ---------- history, tv, addons, settings ----------

fn draw_history(f: &mut Frame, page: &Page, app: &App) {
    if app.history.is_empty() {
        return note(f, page, "history", "everything you stream or download shows up here".into(), MUTED);
    }
    let now = history::now();
    let selected = app.history_selected.min(app.history.len() - 1);
    let rows: Vec<Row> = app
        .history
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mut line = vec![plain(e.title.clone())];
            if let Some(dest) = &e.dest {
                line.push(muted(format!("  → {dest}")));
            }
            let kind = match e.kind {
                history::Kind::Stream => "watched",
                history::Kind::Download => "downloaded",
            };
            Row::new(line)
                .label(if i == 0 { "history" } else { "" })
                .right(muted(format!("{kind} {}", history::format_when(e.at, now))))
                .picked(i == selected)
        })
        .collect();
    flow(f, page, &rows, Some(selected), true);
}

fn draw_tv(f: &mut Frame, page: &Page, app: &App) {
    if app.tv_manage {
        if app.tv_playlists.is_empty() {
            return note(f, page, "playlists", "none yet — press a to add an M3U link or file".into(), MUTED);
        }
        let selected = app.tv_playlist_selected.min(app.tv_playlists.len() - 1);
        let rows: Vec<Row> = app
            .tv_playlists
            .iter()
            .enumerate()
            .map(|(i, p)| Row::new(plain(p.clone())).label(if i == 0 { "playlists" } else { "" }).picked(i == selected))
            .collect();
        return flow(f, page, &rows, Some(selected), true);
    }

    let mut rows = Vec::new();
    if app.tv_filter_active || !app.tv_filter.is_empty() {
        let line = if app.tv_filter_active {
            vec![plain(app.tv_filter.clone()), caret()]
        } else {
            vec![tinted(app.tv_filter.clone(), ACCENT)]
        };
        rows.push(Row::new(line).label("filter"));
        rows.push(blank());
    }

    let channels = app.tv_channels.lock().unwrap();
    let (list, errors) = match &*channels {
        Load::Idle | Load::Loading => return note(f, page, "live tv", "loading playlists…".into(), MUTED),
        Load::Failed(e) => return note(f, page, "live tv", format!("✗ {e}"), BAD),
        Load::Ready((list, errors)) => (list, errors),
    };
    if list.is_empty() {
        let msg = if app.tv_playlists.is_empty() {
            "no playlists yet — press a to add an M3U link or file".to_string()
        } else {
            format!("no channels loaded — {}", errors.join("; "))
        };
        return note(f, page, "live tv", msg, MUTED);
    }

    let visible = crate::tv::filter(list, &app.tv_filter);
    let mut count = format!("{} channels", visible.len());
    if !errors.is_empty() {
        count.push_str(&format!(" · {} playlist(s) failed", errors.len()));
    }
    rows.push(Row::new(muted(count)).label("live tv"));
    rows.push(blank());
    // Playlists can hold tens of thousands of channels: only the stretch on
    // screen becomes rows.
    let room = (page.area.height as usize).saturating_sub(rows.len()).max(1);
    let selected = app.tv_selected.min(visible.len().saturating_sub(1));
    let start = selected.saturating_sub(room - 1);
    let first = rows.len();
    for (i, c) in visible.iter().enumerate().skip(start).take(room) {
        rows.push(
            Row::new(plain(c.name.clone()))
                .label(if i == start { "channels" } else { "" })
                .right(muted(c.group.clone()))
                .picked(i == selected),
        );
    }
    let focus = (!visible.is_empty()).then_some(first + selected - start);
    flow(f, page, &rows, focus, true);
}

fn draw_addons(f: &mut Frame, page: &Page, app: &App) {
    let selected = app.addon_selected.min(app.addons.len().saturating_sub(1));
    let mut rows: Vec<Row> = app
        .addons
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let mut line = vec![if a.enabled { tinted("on   ", GOOD) } else { muted("off  ") }, plain(a.name.clone())];
            if a.is_core() {
                line.push(muted("  core"));
            }
            Row::new(line)
                .label(if i == 0 { "addons" } else { "" })
                .right(muted(a.capabilities()))
                .picked(i == selected)
        })
        .collect();
    if let Some(a) = app.addons.get(selected) {
        rows.push(blank());
        rows.push(Row::new(muted(a.manifest_url.clone())).label("manifest"));
    }
    if !app.addons.iter().any(|a| a.enabled && a.stream) {
        rows.push(blank());
        rows.push(Row::new(muted("streams come from torrent search — press a to add a stream addon")));
    }
    flow(f, page, &rows, (!app.addons.is_empty()).then_some(selected), true);
}

fn draw_settings(f: &mut Frame, page: &Page, app: &App) {
    let selected = app.settings_selected.min(App::SETTINGS_ROWS - 1);
    let mut rows: Vec<Row> = app
        .settings_rows()
        .into_iter()
        .enumerate()
        .map(|(i, (label, value))| {
            Row::new(vec![muted(format!("{label:<18}")), plain(value)])
                .label(if i == 0 { "settings" } else { "" })
                .picked(i == selected)
        })
        .collect();
    rows.push(blank());
    rows.push(Row::new(muted(format!(
        "saved to {}",
        crate::config::tilde(&crate::config::config_dir().join("config.json"))
    ))));
    flow(f, page, &rows, Some(selected), true);
}

// ---------- popups ----------

fn centered_rect(width: u16, height: u16, r: Rect) -> Rect {
    let x = r.x + r.width.saturating_sub(width) / 2;
    let y = r.y + r.height.saturating_sub(height) / 2;
    Rect { x, y, width: width.min(r.width), height: height.min(r.height) }
}

/// A plain panel over the page, with a thin rounded edge. Answers the space
/// inside it.
fn sheet(f: &mut Frame, area: Rect, width: u16, height: u16, title: &str, edge: Color) -> Rect {
    let r = centered_rect(width, height, area);
    f.render_widget(Clear, r);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(fg(edge))
        .title(Span::styled(format!(" {title} "), fg(MUTED)));
    let inner = block.inner(r);
    f.render_widget(block, r);
    Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner }
}

fn draw_help_popup(f: &mut Frame, area: Rect) {
    let inner = sheet(f, area, 72, area.height.saturating_sub(2), "keys", FAINT);

    fn section(s: &'static str) -> Line<'static> {
        Line::from(muted(s))
    }
    fn row(k: &'static str, d: &'static str) -> Line<'static> {
        Line::from(vec![plain("  "), bold(format!("{k:<12}")), muted(d)])
    }

    let lines: Vec<Line> = vec![
        section("anywhere"),
        row("ctrl+h", "history"),
        row("ctrl+j", "downloads"),
        row("?", "these keys"),
        Line::default(),
        section("search"),
        row("/", "search, from any screen"),
        row(":", "commands: browse favorites history tidy …"),
        row("tab", "finish a command · into the list"),
        row("esc", "clear the search, then back to the list"),
        row("ctrl+p", "search torrents or the catalog (Stremio)"),
        Line::default(),
        section("lists of titles"),
        row("j k ↑↓", "move"),
        row("g G", "first, last"),
        row("enter", "open the title"),
        row("f", "star / unstar"),
        row("d / D", "download a film (D picks the folder)"),
        row("tab / b", "next list"),
        Line::default(),
        section("a title"),
        row("↑↓", "move through the episodes, season after season"),
        row("enter", "find sources for the episode · play a source"),
        row("d / D", "download the source (D picks the folder)"),
        row("S", "sources for the whole season, to download in one go"),
        row("t", "search the torrent sites for this title"),
        row("esc", "back from the sources, then out"),
        Line::default(),
        section("more"),
        row("/tv", "live TV from M3U playlists (a add, m manage)"),
        row("/addons", "install stream and subtitle addons"),
        row("/settings", "player, subtitle language, download folder"),
        Line::default(),
        section("torrent search"),
        row("ctrl+f", "filter by name"),
        row("f", "look at the files"),
        row("enter", "stream"),
        row("d / D", "download (D picks the folder)"),
        row("o", "sort: seeders → name → size"),
        row("s / esc", "new search / back"),
        Line::default(),
        section("downloads"),
        row("enter", "files"),
        row("p", "play every file in order"),
        row("a", "add a magnet link, URL or .torrent"),
        row("space", "pause / resume"),
        row("d / D", "remove, keeping / deleting the files"),
        row("tab", "history"),
        row("q / Q", "quit / quit and stop downloading"),
        Line::default(),
        section("history"),
        row("enter", "stream it again"),
        row("d / D", "download (D picks the folder)"),
        row("x", "remove"),
        Line::default(),
        Line::from(muted("any key closes this")),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_quit_popup(f: &mut Frame, area: Rect, app: &App) {
    let inner = sheet(f, area, 58, 8, "quit torflix?", FAINT);
    let n = app.active_download_count();
    let key = |k: &'static str| bold(format!("{k:<6}"));
    let lines = vec![
        Line::from(plain(format!("{n} download{} still going", if n == 1 { "" } else { "s" }))),
        Line::default(),
        Line::from(vec![key("y"), muted("keep downloading in the background")]),
        Line::from(vec![key("n"), muted("quit and pause them until next time")]),
        Line::from(vec![key("esc"), muted("stay")]),
    ];
    f.render_widget(Paragraph::new(lines), Rect { y: inner.y + 1, ..inner });
}

fn draw_confirm_popup(f: &mut Frame, area: Rect, app: &App) {
    let edge = if app.delete_choice == 1 { BAD } else { FAINT };
    let inner = sheet(f, area, 62, 8, "remove this download?", edge);
    let name = app.selected_row().map(|r| r.name).unwrap_or_default();
    let mut lines = vec![Line::from(bold(clip(&name, inner.width as usize))), Line::default()];
    for (i, answer) in App::DELETE_CHOICES.iter().enumerate() {
        let picked = i == app.delete_choice;
        // Deleting the files is the one that can't be undone.
        let color = if i == 1 { BAD } else { ACCENT };
        lines.push(if picked {
            Line::from(vec![tinted("› ", color), Span::styled(answer.to_string(), fg(color).add_modifier(Modifier::BOLD))])
        } else {
            Line::from(vec![plain("  "), muted(*answer)])
        });
    }
    f.render_widget(Paragraph::new(lines), Rect { y: inner.y + 1, ..inner });
}

fn draw_add_popup(f: &mut Frame, area: Rect, app: &App) {
    let w = area.width.saturating_sub(8).clamp(30, 90);
    let title = match app.input_purpose {
        InputPurpose::Torrent => "add a magnet link, URL or .torrent path",
        InputPurpose::Playlist => "add an M3U playlist — URL or file",
        InputPurpose::Addon => "install a Stremio addon — manifest URL",
        InputPurpose::DownloadDir => "download folder — empty for the default",
        InputPurpose::DownloadTo => "download into",
    };
    let inner = sheet(f, area, w, 5, title, FAINT);
    let shown = tail(&app.input, inner.width.saturating_sub(4) as usize);
    let line = Line::from(vec![tinted("› ", ACCENT), plain(shown), caret()]);
    f.render_widget(Paragraph::new(line), Rect { y: inner.y + 1, height: 1, ..inner });
}

/// The folder picker: the folders inside one folder, with the folder itself
/// as the first row, so choosing where a download goes is all arrow keys.
fn draw_picker_popup(f: &mut Frame, area: Rect, app: &App) {
    let Some(picker) = app.picker.as_ref() else { return };
    let w = area.width.saturating_sub(8).clamp(30, 80);
    let h = area.height.saturating_sub(4).clamp(8, 22);
    let title = clip(&crate::config::tilde(&picker.dir), w as usize - 6);
    let inner = sheet(f, area, w, h, &title, FAINT);

    let rows = inner.height as usize;
    // Keep the cursor in view without moving the list about more than needed.
    let first = picker.selected.saturating_sub(rows.saturating_sub(1));
    let lines: Vec<Line> = picker
        .rows
        .iter()
        .enumerate()
        .skip(first)
        .take(rows)
        .map(|(i, row)| {
            let picked = i == picker.selected;
            let name = picker.label(row);
            let (name, color) = match row {
                picker::Row::Use => (name, GOOD),
                picker::Row::Up => (name, MUTED),
                picker::Row::Recent(_) => (name, ACCENT),
                picker::Row::Dir(_) => (format!("{name}/"), Color::Reset),
            };
            let style = if picked { fg(color).add_modifier(Modifier::BOLD) } else { fg(color) };
            Line::from(vec![
                if picked { tinted("› ", ACCENT) } else { plain("  ") },
                Span::styled(clip(&name, inner.width.saturating_sub(2) as usize), style),
            ])
        })
        .collect();
    f.render_widget(Paragraph::new(lines), inner);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playing::Slot;

    fn stats(json: &str) -> crate::rqbit::TorrentStats {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn loading_shows_how_far_until_the_first_frame() {
        let slot = Slot::default();
        let pb = slot.begin("Inception (2010)", Stage::Adding);
        assert_eq!(
            loading_line(&slot.snapshot().unwrap(), None).unwrap(),
            "⧗ loading 2% · adding torrent — Inception (2010)"
        );
        pb.torrent(7);
        pb.stage(Stage::Metadata);
        let s = stats(r#"{"state":"live","live":{"snapshot":{"peer_stats":{"live":12}},"download_speed":{"human_readable":"1.2 MiB/s"}}}"#);
        assert_eq!(
            loading_line(&slot.snapshot().unwrap(), Some(&s)).unwrap(),
            "⧗ loading 5% · finding peers · 12 peers, 1.2 MiB/s — Inception (2010)"
        );
        pb.stage(Stage::Playing);
        assert_eq!(loading_line(&slot.snapshot().unwrap(), Some(&s)), None);
    }

    #[test]
    fn playing_shows_where_you_are() {
        let slot = Slot::default();
        let _pb = slot.begin("x", Stage::Playing);
        let mut np = slot.snapshot().unwrap();
        // Nothing from the player (VLC): nothing to say.
        assert_eq!(playing_clock(&np), None);
        np.player.position = Some(754.0);
        np.player.duration = Some(8880.0);
        assert_eq!(playing_clock(&np).unwrap().0, "▶ 12:34 / 2:28:00 ");
        np.player.paused = true;
        assert_eq!(playing_clock(&np).unwrap().0, "❚❚ 12:34 / 2:28:00 ");
        np.player.stalled = true;
        np.player.buffer_pct = Some(43);
        assert_eq!(playing_clock(&np).unwrap().0, "⧗ buffering 43% ");
    }

    #[test]
    fn prose_wraps_at_words() {
        assert_eq!(
            wrap("a town with a hidden secret experiences strange things", 20),
            vec!["a town with a hidden", "secret experiences", "strange things"]
        );
        assert!(wrap("   ", 20).is_empty());
    }

    #[test]
    fn a_long_list_scrolls_to_keep_the_cursor_in_view() {
        use ratatui::{backend::TestBackend, Terminal};
        let mut term = Terminal::new(TestBackend::new(60, 6)).unwrap();
        let rows: Vec<Row> = (0..20).map(|i| Row::new(plain(format!("row {i}"))).label(if i == 0 { "list" } else { "" }).picked(i == 15)).collect();
        term.draw(|f| {
            let page = Page::new(f.size());
            flow(f, &page, &rows, Some(15), true);
        })
        .unwrap();
        let screen: Vec<String> = (0..6)
            .map(|y| (0..60).map(|x| term.backend().buffer().get(x, y).symbol().to_string()).collect())
            .collect();
        assert!(screen.iter().any(|l| l.contains("┃  row 15")), "{screen:#?}");
        // Scrolled past the top, the list still says what it is.
        assert!(screen[0].trim_start().starts_with("list"), "{screen:#?}");
    }
}
