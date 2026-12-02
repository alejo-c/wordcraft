//! Find, Replace and Go To: one modeless dialog with three tabs. The dialog files requests; this
//! module runs them as commands and reports back in its message line.

use craft::text::find::FindOptions;
use craft::text::ui::find::{FindCheck, FindReplaceDialog, FindRequest, FindTab, GoToKind};
use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::Text;
use craft::ui::patterns::form_dialogs::FormCx;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::sections::{DialogRole, FooterButton, GroupBox};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wordcraft_engine::cmd::find_format::{FormatFilter, HighlightMatch};

use super::find::goto_page;
use super::host::{Asks, DialogHooks, Filed, Settle, WordForm, labelled, open_form, open_with};
use crate::WordApp;

/// The key the dialog is known by.
const KEY: &str = "find";

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct FormattingForm {
    find: Value,
    replacement: Value,
    #[serde(skip)]
    query: String,
    #[serde(skip)]
    with: String,
    #[serde(skip)]
    options: FindOptions,
    #[serde(skip)]
    message: String,
}

struct FindDialog {
    inner: FindReplaceDialog,
    formatting: FormattingForm,
    child: Option<DialogId>,
}

impl StackDialog for FindDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        dialog_id(KEY)
    }

    fn key(&self) -> Option<&str> {
        Some(KEY)
    }

    fn modeless(&self) -> bool {
        true
    }

    fn show(&mut self, ui: &mut egui::Ui, stack: &DialogStack) -> Option<DialogResult<()>> {
        let result = self.inner.show(ui, stack);
        if let Some(message) = self.inner.json_fields().and_then(|v| v.get("message").and_then(Value::as_str).map(str::to_owned))
            && !message.is_empty()
        {
            ui.ctx().accesskit_node_builder(egui::Id::unique("find-formatting-status"), |node| {
                node.set_role(egui::accesskit::Role::Label);
                node.set_live(egui::accesskit::Live::Polite);
                node.set_value(message);
            });
        }
        result
    }

    fn json_fields(&self) -> Option<Value> {
        let mut fields = self.inner.json_fields()?;
        fields["format"] = self.formatting.find.clone();
        fields["withFormat"] = self.formatting.replacement.clone();
        Some(fields)
    }

    fn set_json_field(&mut self, ctx: &egui::Context, field: &str, value: Value) -> Result<(), String> {
        match field {
            "format" | "withFormat" => Err(tl!("Use the formatting options dialog to change formatting.").to_string()),
            _ => self.inner.set_json_field(ctx, field, value),
        }
    }

    fn cancelled(&mut self, ctx: &egui::Context) {
        self.inner.cancelled(ctx);
    }
}

fn decorations() -> [(&'static str, &'static str); 9] {
    [
        ("bold", tl!("Bold")),
        ("italic", tl!("Italic")),
        ("underline", tl!("Underline")),
        ("strike", tl!("Strikethrough")),
        ("superscript", tl!("Superscript")),
        ("subscript", tl!("Subscript")),
        ("smallCaps", tl!("Small caps")),
        ("allCaps", tl!("All caps")),
        ("hidden", tl!("Hidden")),
    ]
}

fn format_fields(ui: &mut egui::Ui, format: &mut Value, replacing: bool) {
    let prefix = if replacing { tl!("Replacement") } else { tl!("Find") };
    for (key, label) in decorations() {
        let choices = [
            Entry::new(None::<bool>, if replacing { tl!("Unchanged") } else { tl!("Any") }),
            Entry::new(Some(true), if replacing { tl!("On") } else { tl!("Yes") }),
            Entry::new(Some(false), if replacing { tl!("Off") } else { tl!("No") }),
        ];
        let label = format!("{prefix}: {label}");
        let out = labelled(ui, label, |label, ui| Select::new(label, Bind::given(format.get(key).and_then(Value::as_bool)), &choices).show(ui));
        if let Some(value) = out.and_then(|out| out.events.value().copied()) {
            if !format.is_object() {
                *format = json!({});
            }
            if let Some(object) = format.as_object_mut() {
                match value {
                    Some(on) => {
                        object.insert(key.into(), json!(on));
                    }
                    None => {
                        object.remove(key);
                    }
                }
            }
        }
    }
}

fn has_format(value: &Value) -> bool {
    value.as_object().is_some_and(|o| o.values().any(|v| !v.is_null()))
}

impl WordForm for FormattingForm {
    fn key(&self) -> &'static str {
        "findFormatting"
    }

    fn title(&self) -> Label {
        tl!("Find and Replace Formatting").into()
    }

    fn body(&mut self, ui: &mut egui::Ui, _cx: &mut FormCx<'_, '_>, _asks: &mut Vec<Asks>) -> bool {
        ui.columns(2, |columns| {
            GroupBox::new(tl!("Find formatting"), None).show(&mut columns[0], |ui, _| format_fields(ui, &mut self.find, false));
            GroupBox::new(tl!("Replacement formatting"), None).show(&mut columns[1], |ui, _| format_fields(ui, &mut self.replacement, true));
        });
        let valid = [&self.find, &self.replacement].into_iter().all(|v| !(v["superscript"] == true && v["subscript"] == true));
        if !valid {
            Text::new(tl!("Superscript and subscript cannot both be on.")).show(ui);
        }
        if self.query.is_empty() {
            Text::new(tl!("Find what is empty. The buttons below search by formatting alone.")).show(ui);
        }
        if !self.message.is_empty() {
            Text::new(self.message.clone()).show(ui);
            ui.ctx().accesskit_node_builder(egui::Id::unique("formatting-search-status"), |node| {
                node.set_role(egui::accesskit::Role::Label);
                node.set_live(egui::accesskit::Live::Polite);
                node.set_value(self.message.clone());
            });
        }
        valid
    }

    fn commands(&self) -> Vec<(String, Value)> {
        Vec::new()
    }

    fn prepare(&mut self, app: &WordApp) {
        if let Some(fields) = app.dialog_host.get_by_id::<FindDialog>(dialog_id(KEY)).and_then(StackDialog::json_fields) {
            self.query = fields["find"].as_str().unwrap_or_default().to_string();
            self.with = fields["replace"].as_str().unwrap_or_default().to_string();
            self.options = serde_json::from_value(fields).unwrap_or_default();
        }
    }

    fn extra_buttons(&self) -> Vec<FooterButton> {
        let mut buttons = vec![FooterButton::new(tl!("No Formatting"), DialogRole::Other).stays_open(true)];
        if self.query.is_empty() {
            let find = has_format(&self.find);
            let replace = find && (has_format(&self.replacement) || !self.with.is_empty());
            buttons.extend([
                FooterButton::new(tl!("Find Next"), DialogRole::Other).stays_open(true).enabled(find),
                FooterButton::new(tl!("Replace"), DialogRole::Other).stays_open(true).enabled(replace),
                FooterButton::new(tl!("Replace All"), DialogRole::Other).stays_open(true).enabled(replace),
            ]);
        }
        buttons
    }

    fn extra(&mut self, at: usize) -> Vec<(String, Value)> {
        self.message.clear();
        let command = match at {
            0 => {
                self.find = Value::Null;
                self.replacement = Value::Null;
                return Vec::new();
            }
            1 => "edit.findNext",
            2 => "edit.replace",
            3 => "edit.replaceAll",
            _ => return Vec::new(),
        };
        vec![(command.into(), params(&self.query, &self.with, &self.options, self))]
    }

    fn applied(&mut self, _app: &mut WordApp, filed: Filed, result: Result<&[Value], &str>) {
        let Filed::Extra(at) = filed else { return };
        self.message = match result {
            Err(error) => error.to_string(),
            Ok(values) if at > 0 => values.first().map_or_else(String::new, |v| {
                if at == 1 {
                    crate::i18n::fmt(
                        tl!("Match {index} of {count}"),
                        &[("index", &(v["index"].as_u64().unwrap_or(0) + 1).to_string()), ("count", &v["count"].to_string())],
                    )
                } else {
                    crate::i18n::fmt(tl!("Replacements: {count}"), &[("count", &v["replaced"].to_string())])
                }
            }),
            Ok(_) => String::new(),
        };
    }
}

fn filter_value(filter: &FormatFilter) -> Value {
    let color = filter.color.map(|c| match c {
        wordcraft_doc::TextColor::Auto => "auto".to_string(),
        wordcraft_doc::TextColor::Rgb(c) => c.hex(),
    });
    let highlight = filter.highlight.map(|h| match h {
        HighlightMatch::Any => json!(true),
        HighlightMatch::Is(h) => json!(h.ooxml()),
    });
    json!({
        "bold": filter.bold, "italic": filter.italic, "underline": filter.underline,
        "strike": filter.strike, "smallCaps": filter.small_caps, "allCaps": filter.all_caps,
        "hidden": filter.hidden, "subscript": filter.subscript, "superscript": filter.superscript,
        "font": filter.font, "size": filter.size, "color": color, "highlight": highlight,
        "style": filter.style.as_ref().map(|s| &s.id),
    })
}

fn formatting_message(message: &str, formatting: &FormattingForm) -> String {
    let mut lines = Vec::new();
    if !message.is_empty() {
        lines.push(message.to_string());
    }
    for (value, prefix) in [(&formatting.find, tl!("Find formatting")), (&formatting.replacement, tl!("Replacement formatting"))] {
        let mut names: Vec<String> = decorations()
            .into_iter()
            .filter_map(|(key, label)| {
                value.get(key).and_then(Value::as_bool).map(|on| format!("{label}: {}", if on { tl!("Yes") } else { tl!("No") }))
            })
            .collect();
        for (key, label) in
            [("font", tl!("Font")), ("size", tl!("Size")), ("color", tl!("Color")), ("highlight", tl!("Highlight")), ("style", tl!("Style"))]
        {
            if let Some(v) = value.get(key).filter(|v| !v.is_null()) {
                names.push(format!("{label}: {}", v.as_str().map_or_else(|| v.to_string(), str::to_string)));
            }
        }
        if !names.is_empty() {
            lines.push(format!("{prefix}: {}", names.join(", ")));
        }
    }
    lines.join("\n")
}

/// Opens the named tab (`find`, `replace`, `goto`); an open dialog switches tab and query and keeps
/// everything else the user typed.
pub(super) fn open(app: &mut WordApp, name: &str, _params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    let tab = match name {
        "find" => FindTab::Find,
        "replace" => FindTab::Replace,
        "goto" => FindTab::GoTo,
        _ => return None,
    };
    let query = query(app);
    let id = dialog_id(KEY);
    if let Some(open) = app.dialog_host.get_mut_by_id::<FindDialog>(id) {
        open.inner.show_tab(tab, Some(query));
        return Some(id);
    }
    let dialog = build(app, tab, query);
    Some(open_with(app, parent, dialog, DialogHooks { prepare: Some(prepare), settle }))
}

/// The selection's text when there is one, else the last Find what.
fn query(app: &WordApp) -> String {
    let s = &app.session;
    if s.sel.is_collapsed() { s.find.query.clone() } else { s.selected_text() }
}

/// The Go To kinds; bookmark names starting with `_` are hidden ones.
fn kinds(app: &WordApp) -> Vec<GoToKind> {
    let bookmarks: Vec<String> = app.session.doc.bookmarks().into_iter().map(|(n, _)| n).filter(|n| !n.starts_with('_')).collect();
    vec![
        GoToKind::typed(tl!("Page"), tl!("Type +2 or -1 to move from the page you are on."), true),
        GoToKind::named(tl!("Bookmark"), bookmarks, tl!("This document has no bookmarks.")),
    ]
}

fn build(app: &WordApp, tab: FindTab, query: String) -> FindDialog {
    let s = &app.session;
    let options = FindOptions {
        match_case: s.find.match_case,
        whole_word: s.find.whole_word,
        prefix: s.find.match_prefix,
        suffix: s.find.match_suffix,
        ignore_punctuation: s.find.ignore_punct,
        ignore_space: s.find.ignore_space,
        wildcards: s.find.wildcards,
        regex: s.find.regex,
        ..FindOptions::default()
    };
    let formatting = FormattingForm { find: s.find.format.as_ref().map_or(Value::Null, filter_value), ..FormattingForm::default() };
    let mut inner = FindReplaceDialog::new(query, tab)
        .word(true)
        .options(options)
        .highlighted(s.find.highlight)
        .replace_with(s.find.replace.clone())
        .go_to_kinds(kinds(app))
        .checks(vec![FindCheck::new("formattingOptions", tl!("Show formatting options"), false)]);
    inner.set_message(formatting_message("", &formatting));
    FindDialog { inner, formatting, child: None }
}

/// Keeps the bookmark names current while the dialog is open.
fn prepare(app: &mut WordApp, id: DialogId) {
    let kinds = kinds(app);
    if let Some(d) = app.dialog_host.get_mut_by_id::<FindDialog>(id) {
        d.inner.set_go_to_kinds(kinds);
    }
}

fn settle(app: &mut WordApp, ctx: &egui::Context, id: DialogId) -> Settle {
    let (answers, rest): (Vec<_>, Vec<_>) =
        std::mem::take(&mut app.dialog_answers).into_iter().partition(|(parent, key, _)| *parent == id && key == "findFormatting");
    app.dialog_answers = rest;
    let open = app.dialog_host.open_dialogs();
    let (request, formatting, edit) = match app.dialog_host.get_mut_by_id::<FindDialog>(id) {
        Some(d) => {
            for (_, _, value) in answers {
                if let Ok(form) = serde_json::from_value::<FormattingForm>(value) {
                    d.formatting = form;
                    d.inner.set_message(formatting_message("", &d.formatting));
                }
            }
            if d.child.is_some_and(|child| !open.iter().any(|o| o.id == child)) {
                d.child = None;
                let _ = d.inner.set_json_field(ctx, "formattingOptions", json!(false));
            }
            let edit = d.child.is_none() && d.inner.checked("formattingOptions") == Some(true);
            (d.inner.take_request(), d.formatting.clone(), edit)
        }
        None => {
            let _ = app.dialog_host.take_by_id::<FindDialog>(id);
            return Settle::Done;
        }
    };
    if edit {
        let child = open_form(app, Some(id), formatting.clone());
        if let Some(d) = app.dialog_host.get_mut_by_id::<FindDialog>(id) {
            d.child = Some(child);
        }
    }
    if let Some(request) = request {
        let message = run_request(app, request, &formatting);
        if let Some(d) = app.dialog_host.get_mut_by_id::<FindDialog>(id) {
            d.inner.set_message(formatting_message(&message, &formatting));
        }
    }
    Settle::Keep
}

fn params(query: &str, with: &str, o: &FindOptions, formatting: &FormattingForm) -> Value {
    json!({
        "text": query,
        "with": with,
        "matchCase": o.match_case,
        "wholeWord": o.whole_word,
        "regex": o.regex,
        "wildcards": o.wildcards,
        "matchPrefix": o.prefix,
        "matchSuffix": o.suffix,
        "ignorePunct": o.ignore_punctuation,
        "ignoreSpace": o.ignore_space,
        "format": if has_format(&formatting.find) { formatting.find.clone() } else { Value::Null },
        "withFormat": if has_format(&formatting.replacement) { formatting.replacement.clone() } else { Value::Null },
    })
}

/// Runs a request; the line the dialog shows afterwards (empty clears it).
fn run_request(app: &mut WordApp, request: FindRequest, formatting: &FormattingForm) -> String {
    match request {
        FindRequest::FindNext { query, options, .. } => {
            // One step per request: `edit.find` would select a match itself, and the step after it skip one.
            match app.run("edit.findNext", params(&query, "", &options, formatting)) {
                Ok(r) => crate::i18n::fmt(
                    tl!("Match {index} of {count}"),
                    &[("index", &(r["index"].as_u64().unwrap_or(0) + 1).to_string()), ("count", &r["count"].to_string())],
                ),
                Err(e) => e,
            }
        }
        FindRequest::Replace { query, with, options, .. } => match app.run("edit.replace", params(&query, &with, &options, formatting)) {
            Ok(_) => String::new(),
            Err(e) => e,
        },
        FindRequest::ReplaceAll { query, with, options, .. } => match app.run("edit.replaceAll", params(&query, &with, &options, formatting)) {
            Ok(r) => crate::i18n::fmt(tl!("All done. We made {count} replacements."), &[("count", &r["replaced"].to_string())]),
            Err(e) => e,
        },
        FindRequest::Highlight { query, options, on, .. } => {
            let mut p = params(&query, "", &options, formatting);
            p["highlight"] = json!(on);
            match app.run("edit.advancedFind", p) {
                Ok(r) if on => crate::i18n::fmt(tl!("{count} items highlighted"), &[("count", &r["count"].to_string())]),
                Ok(_) => String::new(),
                Err(e) => e,
            }
        }
        FindRequest::GoTo { kind: 0, target, .. } => match goto_page(&target) {
            Some(p) => go(app, p),
            None => tl!("Type a page number, or +2 / -1.").to_string(),
        },
        FindRequest::GoTo { kind: 1, target, .. } if !target.is_empty() => go(app, json!({"bookmark": target})),
        FindRequest::GoToStep { kind: 0, forward, .. } => go(app, json!({"pageBy": if forward { 1 } else { -1 }})),
        _ => String::new(),
    }
}

fn go(app: &mut WordApp, p: Value) -> String {
    match app.run("edit.goto", p) {
        Ok(_) => String::new(),
        Err(e) => e,
    }
}
