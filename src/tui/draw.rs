//! Drawing of the TUI (spec `tui` FR-9, FR-10, FR-15, FR-18, FR-22, FR-27, FR-29,
//! FR-45 to FR-53, FR-61 to FR-63, FR-74, FR-76).

use std::collections::BTreeMap;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Bar, BarChart, Block, Clear, List, ListState, Paragraph, Wrap};

use super::{App, FileRow, Modal, QUIT_PROMPT, edit, help};
use crate::finding::{Finding, Severity};
use crate::rules;
use crate::runner::Outcome;

/// The labels of the tab bar (FR-9), joined by two spaces.
const TABS: [&str; 3] = ["[1] Lint", "[2] Dictionary", "[3] Config"];

/// The lines of the `Keys` popup (FR-51).
const HELP: [&str; 18] = [
    "1/2/3 Tab S-Tab  switch tab",
    "j/k Down/Up      move",
    "g/G Home/End     first/last",
    "Ctrl+D/Ctrl+U    10 rows down/up",
    "h/l              leave/enter pane",
    "Space            toggle rule",
    "s                cycle severity",
    "i/Enter          edit option",
    "x                reset option",
    "a/e/d            add/edit/delete entry",
    "p                add preset terms",
    "r                run lint",
    "f                select files",
    "F                fix files",
    "t                write TODO file",
    ":w :q :wq :q!    save/quit",
    "Ctrl+S/Ctrl+C    save/quit",
    "?                this help",
];

/// The most bars in the `Findings per rule` chart (FR-53).
const MAX_BARS: usize = 5;

/// Draws the whole screen; see [`App::draw`].
pub(super) fn draw(app: &App, frame: &mut Frame) {
    let area = frame.area();
    if area.width < 80 || area.height < 24 {
        let message = "Terminal too small: need at least 80x24";
        return frame.render_widget(Paragraph::new(message), area);
    }
    let line = Constraint::Length(1);
    let [bar, body, hint, status] =
        Layout::vertical([line, Constraint::Min(0), line, line]).areas(area);
    let version = format!("md-lint {}", crate::VERSION);
    let width = Constraint::Length(version.chars().count() as u16);
    let [tabs, version_area] = Layout::horizontal([Constraint::Min(0), width]).areas(bar);
    frame.render_widget(tab_bar(app), tabs);
    frame.render_widget(version, version_area);
    match app.tab {
        0 => lint_tab(app, frame, body),
        1 => dictionary_tab(app, frame, body),
        _ => config_tab(app, frame, body),
    }
    frame.render_widget(Paragraph::new(hint_line(app)), hint);
    frame.render_widget(Paragraph::new(app.status.as_str()), status);
    popup(app, frame, area);
}

/// The tab bar with the selected tab bold and reversed and ` *` at its end while there
/// are unsaved changes (FR-9).
fn tab_bar(app: &App) -> Line<'static> {
    let mut spans = Vec::new();
    for (index, label) in TABS.into_iter().enumerate() {
        let style = if index == app.tab {
            Modifier::BOLD | Modifier::REVERSED
        } else {
            Modifier::empty()
        };
        spans.push(Span::styled(label, style));
        spans.push(Span::raw("  "));
    }
    spans.pop();
    if app.unsaved() {
        spans.push(Span::raw(" *"));
    }
    Line::from(spans)
}

/// The key-hint line (FR-46), or the open command input (FR-41).
fn hint_line(app: &App) -> String {
    let text = match (&app.modal, app.tab, app.option) {
        (Modal::Command(text), ..) => return format!(":{text}_"),
        (Modal::Files(..), ..) => "j/k move  l/h open/close  Space toggle  a all  Esc close",
        (Modal::Input(_) | Modal::Quit | Modal::Delete | Modal::Presets | Modal::Fix, ..) => {
            "Enter apply  Esc cancel"
        }
        (_, 0, _) => "j/k scroll  r run  f files  F fix  t todo  ? help  q quit",
        (_, 1, _) => "j/k move  h/l box  a add  e edit  d delete  p presets  ? help  q quit",
        (_, _, None) => "j/k move  Space toggle  s severity  l/Enter options  ? help  q quit",
        (_, _, Some(_)) => "j/k move  i/Enter edit  x reset  h/Esc back  ? help",
    };
    text.to_string()
}

/// A bordered box titled `title`; its border is cyan when it has the selection (FR-45).
fn boxed(title: String, focused: bool) -> Block<'static> {
    let block = Block::bordered().title(title);
    if focused {
        block.border_style(Color::Cyan)
    } else {
        block
    }
}

/// Draws a list in `block` with `selected` marked by `> `, reversed and kept in view.
fn list(frame: &mut Frame, area: Rect, block: Block, items: Vec<Line>, selected: Option<usize>) {
    let list = List::new(items)
        .block(block)
        .highlight_symbol("> ")
        .highlight_style(Modifier::REVERSED);
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(list, area, &mut state);
}

/// One row of the rule list with its colors (FR-15, FR-47).
fn rule_line(app: &App, rule: &dyn rules::Rule) -> Line<'static> {
    let config = app.config.rules.get(rule.id());
    let mark = if config.is_some_and(|config| config.enabled) {
        "[x]".green()
    } else {
        "[ ]".dark_gray()
    };
    let severity = match config.and_then(|config| config.severity) {
        Some(Severity::Error) => "error".red(),
        Some(Severity::Warning) => "warning".yellow(),
        None => "default".into(),
    };
    Line::from(vec![mark, format!(" {}  ", rule.id()).into(), severity])
}

/// The Config tab: the rule list on the left (FR-15), the options of the selected rule
/// on the right (FR-18), each in a box (FR-45).
fn config_tab(app: &App, frame: &mut Frame, area: Rect) {
    let [left, right] =
        Layout::horizontal([Constraint::Length(42), Constraint::Min(0)]).areas(area);
    let lines = rules::all().iter().map(|rule| rule_line(app, *rule));
    let block = boxed("Rules".to_string(), app.option.is_none());
    list(frame, left, block, lines.collect(), Some(app.rule));
    let rule = app.selected_rule();
    // Help is 7 text lines plus borders on top; Options takes the rest (FR-61).
    let [help, right] = Layout::vertical([Constraint::Length(9), Constraint::Min(0)]).areas(right);
    frame.render_widget(help_box(app, rule), help);
    let block = boxed(format!("Options: {}", rule.id()), app.option.is_some());
    if rule.options().is_empty() {
        return frame.render_widget(Paragraph::new("No options.").block(block), right);
    }
    let option_line = |spec: &crate::config::OptionSpec| {
        let set = edit::is_set(&app.doc, rule.id(), spec.name);
        let mark = if set { "" } else { "  (default)" };
        Line::from(format!(
            "{} = {}{mark}",
            spec.name,
            app.option_value(spec.name)
        ))
    };
    let lines = rule.options().iter().map(option_line).collect();
    list(frame, right, block, lines, app.option);
}

/// The Help box: the selected rule's description (FR-62), or the selected option's
/// description, type and default, and example (FR-63), wrapped at word boundaries (FR-61).
fn help_box(app: &App, rule: &dyn rules::Rule) -> Paragraph<'static> {
    let option = app.option.and_then(|index| rule.options().get(index));
    let lines = match option {
        None => vec![Line::from(help::rule_description(rule.id()))],
        Some(spec) => {
            let (description, example) = help::option_help(rule.id(), spec.name);
            vec![
                Line::from(description),
                Line::from(format!(
                    "Type: {}  Default: {}",
                    spec.kind.name(),
                    spec.default_value()
                )),
                Line::from(format!("Example: {} = {example}", spec.name)),
            ]
        }
    };
    Paragraph::new(lines)
        .block(boxed("Help".to_string(), false))
        .wrap(Wrap { trim: true })
}

/// The Dictionary tab: the terms box titled with the file on the left (FR-22), the
/// acronyms box on the right (FR-54); only the focused box shows its selection (FR-55).
fn dictionary_tab(app: &App, frame: &mut Frame, area: Rect) {
    let [left, right] = Layout::horizontal([Constraint::Fill(1); 2]).areas(area);
    let terms = app.terms.iter().map(|term| {
        let variants = term.variants.join(", ");
        Line::from(format!("{} <- {variants}", term.preferred))
    });
    let block = boxed(
        format!("Dictionary: {}", app.config_file),
        !app.acronym_focus,
    );
    let selected = (!app.acronym_focus).then_some(app.term);
    entries(frame, left, block, terms.collect(), selected, "No terms.");
    let acronyms = app.acronyms.iter();
    let acronyms =
        acronyms.map(|acronym| Line::from(format!("{}  {}", acronym.name, acronym.expansion)));
    let block = boxed("Acronyms".to_string(), app.acronym_focus);
    let selected = app.acronym_focus.then_some(app.acronym);
    entries(
        frame,
        right,
        block,
        acronyms.collect(),
        selected,
        "No acronyms.",
    );
}

/// Draws a dictionary list, or `empty` when it has no lines (FR-22, FR-54).
fn entries(
    frame: &mut Frame,
    area: Rect,
    block: Block,
    lines: Vec<Line>,
    selected: Option<usize>,
    empty: &str,
) {
    if lines.is_empty() {
        return frame.render_widget(Paragraph::new(empty).block(block), area);
    }
    list(frame, area, block, lines, selected);
}

/// The Lint tab: the findings box titled with the targets (FR-27), holding `Linting...`
/// (FR-28) or the scrolled findings (FR-29), then the summary line below the box, so it
/// does not end with a border, and the chart (FR-53).
fn lint_tab(app: &App, frame: &mut Frame, area: Rect) {
    let block = boxed(format!("Targets: {}", app.targets.join(" ")), true);
    let outcome = app.outcome.as_ref().filter(|_| app.run.is_none());
    let bars = outcome.map(chart_bars).unwrap_or_default();
    let chart_height = if bars.is_empty() { 0 } else { bars.len() + 2 };
    let [findings, summary, chart] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(u16::from(outcome.is_some())),
        Constraint::Length(chart_height as u16),
    ])
    .areas(area);
    let lines = match outcome {
        _ if app.run.is_some() => vec![Line::from("Linting...")],
        // Two rows are taken by the borders.
        Some(outcome) => result_lines(outcome, app.scroll, findings.height.saturating_sub(2)),
        None => Vec::new(),
    };
    frame.render_widget(Paragraph::new(lines).block(block), findings);
    if let Some(outcome) = outcome {
        frame.render_widget(summary_line(outcome), summary);
    }
    if !bars.is_empty() {
        let block = boxed("Findings per rule".to_string(), false);
        let widget = BarChart::horizontal(bars).bar_gap(0).block(block);
        frame.render_widget(widget, chart);
    }
}

/// The bars of FR-53: findings per rule, most first, then by rule id, at most 5.
fn chart_bars(outcome: &Outcome) -> Vec<Bar<'static>> {
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for finding in &outcome.findings {
        *counts.entry(finding.rule).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    // Stable sort: equal counts keep the byte-wise rule order of the map.
    counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    let bar = |(rule, count): (&str, u64)| Bar::with_label(rule.to_string(), count);
    counts.into_iter().take(MAX_BARS).map(bar).collect()
}

/// A finding line, red for errors and yellow for warnings (FR-48).
fn finding_line(finding: &Finding) -> Line<'static> {
    let color = match finding.severity {
        Severity::Error => Color::Red,
        Severity::Warning => Color::Yellow,
    };
    Line::styled(finding.to_string(), color)
}

/// At most `room` findings from `scroll` on, or `No findings.` (FR-29).
fn result_lines(outcome: &Outcome, scroll: usize, room: u16) -> Vec<Line<'static>> {
    if outcome.findings.is_empty() {
        return vec![Line::from("No findings.")];
    }
    let findings = outcome.findings.iter().skip(scroll).take(usize::from(room));
    findings.map(finding_line).collect()
}

/// The bold summary line of a run (FR-29, FR-48).
fn summary_line(outcome: &Outcome) -> Line<'static> {
    let count = |severity| {
        let of = |finding: &&Finding| finding.severity == severity;
        outcome.findings.iter().filter(of).count()
    };
    let summary = format!(
        "{} errors, {} warnings in {} files",
        count(Severity::Error),
        count(Severity::Warning),
        outcome.files
    );
    Line::styled(summary, Style::new().bold())
}

/// The prompt of FR-25 for the selected term, or of FR-58 for the selected acronym.
fn delete_prompt(app: &App) -> String {
    if app.acronym_focus {
        let name = app
            .acronyms
            .get(app.acronym)
            .map(|acronym| acronym.name.as_str());
        format!("Delete acronym '{}'? (y/n)", name.unwrap_or_default())
    } else {
        let preferred = app.terms.get(app.term).map(|term| term.preferred.as_str());
        format!("Delete term '{}'? (y/n)", preferred.unwrap_or_default())
    }
}

/// Draws the open input, prompt or help as a bordered popup in the middle of the screen
/// (FR-49 to FR-51).
fn popup(app: &App, frame: &mut Frame, area: Rect) {
    let (title, lines, width) = match &app.modal {
        Modal::None | Modal::Command(_) => return,
        Modal::Quit => ("Confirm", vec![QUIT_PROMPT.to_string()], 60),
        Modal::Delete => ("Confirm", vec![delete_prompt(app)], 60),
        Modal::Presets => ("Confirm", vec!["Add preset terms? (y/n)".to_string()], 60),
        Modal::Fix => ("Confirm", vec!["Fix files in place? (y/n)".to_string()], 60),
        // The `_` marks the cursor, which is always at the end of the text.
        Modal::Input(input) => ("Input", vec![format!("{}{}_", input.label, input.text)], 60),
        Modal::Help => ("Keys", HELP.map(String::from).to_vec(), 40),
        Modal::Files(files, selected) => return files_popup(app, frame, area, files, *selected),
    };
    let height = lines.len() as u16 + 2;
    let area = area.centered(Constraint::Length(width), Constraint::Length(height));
    let lines: Vec<Line> = lines.into_iter().map(Line::from).collect();
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(title)),
        area,
    );
}

/// The `Files` popup: the shown rows of the tree of the files of the targets (FR-91),
/// each row checked when it will be linted, indented by its depth and directory rows with
/// their fold marker, or `No files.` (FR-74, FR-76, FR-86). At most 4 rows shorter than
/// the screen; the list scrolls.
fn files_popup(app: &App, frame: &mut Frame, area: Rect, rows: &[FileRow], selected: usize) {
    let shown = super::shown(rows);
    let height = (shown.len().max(1) as u16 + 2).min(area.height.saturating_sub(4));
    let area = area.centered(Constraint::Length(60), Constraint::Length(height));
    frame.render_widget(Clear, area);
    let block = Block::bordered().title("Files");
    let line = |&index: &usize| {
        let row = &rows[index];
        let mark = if app.row_checked(rows, index) {
            "[x]"
        } else {
            "[ ]"
        };
        let fold = match (row.dir, row.open) {
            (false, _) => "",
            (true, false) => "▸ ",
            (true, true) => "▾ ",
        };
        Line::from(format!(
            "{}{fold}{mark} {}",
            "  ".repeat(row.depth),
            row.name
        ))
    };
    let lines = shown.iter().map(line).collect();
    entries(frame, area, block, lines, Some(selected), "No files.");
}
