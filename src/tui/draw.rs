//! Drawing of the TUI (spec `tui` FR-9, FR-10, FR-15, FR-18, FR-22, FR-27, FR-29).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListState, Paragraph};

use super::{App, Modal, QUIT_PROMPT, edit};
use crate::finding::Severity;
use crate::rules;
use crate::runner::Outcome;

/// The labels of the tab bar (FR-9), joined by two spaces.
const TABS: [&str; 3] = ["[1] Rules", "[2] Dictionary", "[3] Lint"];

/// Draws the whole screen; see [`App::draw`].
pub(super) fn draw(app: &App, frame: &mut Frame) {
    let area = frame.area();
    if area.width < 80 || area.height < 24 {
        let message = "Terminal too small: need at least 80x24";
        return frame.render_widget(Paragraph::new(message), area);
    }
    let line = Constraint::Length(1);
    let [bar, body, prompt, status] =
        Layout::vertical([line, Constraint::Min(0), line, line]).areas(area);
    frame.render_widget(tab_bar(app), bar);
    match app.tab {
        0 => rules_tab(app, frame, body),
        1 => dictionary_tab(app, frame, body),
        _ => frame.render_widget(Paragraph::new(lint_tab(app, body.height)), body),
    }
    modal(app, frame, prompt);
    frame.render_widget(Paragraph::new(app.status.as_str()), status);
}

/// The tab bar with the selected tab highlighted and ` *` at its end while there are
/// unsaved changes (FR-9).
fn tab_bar(app: &App) -> Line<'static> {
    let mut spans = Vec::new();
    for (index, label) in TABS.into_iter().enumerate() {
        let style = if index == app.tab {
            Modifier::REVERSED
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

/// Draws a list with `selected` marked by `> ` and kept in view.
fn list(frame: &mut Frame, area: Rect, items: Vec<String>, selected: Option<usize>) {
    let list = List::new(items)
        .highlight_symbol("> ")
        .highlight_style(Modifier::REVERSED);
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(list, area, &mut state);
}

/// The Rules tab: the rule list on the left (FR-15), the options of the selected rule
/// on the right (FR-18).
fn rules_tab(app: &App, frame: &mut Frame, area: Rect) {
    let [left, right] =
        Layout::horizontal([Constraint::Length(42), Constraint::Min(0)]).areas(area);
    let rule_line = |rule: &&dyn rules::Rule| {
        let config = app.config.rules.get(rule.id());
        let mark = if config.is_some_and(|config| config.enabled) {
            'x'
        } else {
            ' '
        };
        let severity = config.and_then(|config| config.severity);
        let severity = severity.map_or("default", Severity::as_str);
        format!("[{mark}] {}  {severity}", rule.id())
    };
    let lines = rules::all().iter().map(rule_line).collect();
    list(frame, left, lines, Some(app.rule));
    let rule = app.selected_rule();
    if rule.options().is_empty() {
        return frame.render_widget(Paragraph::new("No options."), right);
    }
    let option_line = |spec: &crate::config::OptionSpec| {
        let set = edit::is_set(&app.doc, rule.id(), spec.name);
        let mark = if set { "" } else { "  (default)" };
        format!("{} = {}{mark}", spec.name, app.option_value(spec.name))
    };
    let lines = rule.options().iter().map(option_line).collect();
    list(frame, right, lines, app.option);
}

/// The Dictionary tab: the file, then one line per term (FR-22).
fn dictionary_tab(app: &App, frame: &mut Frame, area: Rect) {
    let [head, body] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    let title = format!("Dictionary: {}", app.dictionary_shown());
    frame.render_widget(Paragraph::new(title), head);
    if app.terms.is_empty() {
        return frame.render_widget(Paragraph::new("No terms."), body);
    }
    let term_line = |term: &crate::rules::word_lint::Term| {
        format!("{} <- {}", term.preferred, term.variants.join(", "))
    };
    let lines = app.terms.iter().map(term_line).collect();
    list(frame, body, lines, Some(app.term));
}

/// The text of the Lint tab for a body of `height` rows: the targets (FR-27), then
/// `Linting...` (FR-28) or the scrolled findings and the summary (FR-29).
fn lint_tab(app: &App, height: u16) -> String {
    let mut lines = vec![format!("Targets: {}", app.targets.join(" "))];
    if app.run.is_some() {
        lines.push("Linting...".to_string());
    } else if let Some(outcome) = &app.outcome {
        // Two rows are taken by the targets and the summary.
        let room = usize::from(height.saturating_sub(2));
        lines.extend(result_lines(outcome, app.scroll, room));
    }
    lines.join("\n")
}

/// At most `room` findings from `scroll` on, or `No findings.`, then the summary line.
fn result_lines(outcome: &Outcome, scroll: usize, room: usize) -> Vec<String> {
    let findings = outcome.findings.iter().skip(scroll).take(room);
    let mut lines: Vec<_> = findings.map(ToString::to_string).collect();
    if outcome.findings.is_empty() {
        lines.push("No findings.".to_string());
    }
    let count = |severity| {
        let of = |finding: &&crate::finding::Finding| finding.severity == severity;
        outcome.findings.iter().filter(of).count()
    };
    lines.push(format!(
        "{} errors, {} warnings in {} files",
        count(Severity::Error),
        count(Severity::Warning),
        outcome.files
    ));
    lines
}

/// Draws the open prompt or text input on the line above the status line.
fn modal(app: &App, frame: &mut Frame, area: Rect) {
    let text = match &app.modal {
        Modal::None => return,
        Modal::Quit => QUIT_PROMPT.to_string(),
        Modal::Delete => {
            let preferred = app.terms.get(app.term).map(|term| term.preferred.as_str());
            format!("Delete term '{}'? (y/n)", preferred.unwrap_or_default())
        }
        // The `_` marks the cursor, which is always at the end of the text.
        Modal::Input(input) => format!("{}{}_", input.label, input.text),
    };
    frame.render_widget(Paragraph::new(text), area);
}
