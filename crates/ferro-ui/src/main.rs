use ferro_core::model::{ExecutionReport, RequestSpec};
use ferro_core::parser::parse_http_file;
use ferro_core::runner::{
    build_http_client, execute_request, format_as_curl, pretty_print_json_or_raw,
};
use ferro_core::{discover_collections, load_merged_vars};
use gpui::{
    actions, div, prelude::*, px, rgb, size, App, Bounds, ClipboardItem, Context, KeyBinding,
    SharedString, Window, WindowBounds, WindowOptions,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const STARTER_HTTP: &str = include_str!("../../../requests/00-starter.http");

actions!(ferro, [SendRequest, CopyAsCurl, ReloadWorkspace, NextRequest, PrevRequest, Quit]);

struct FerroApp {
    root: PathBuf,
    runtime: Arc<tokio::runtime::Runtime>,
    requests: Vec<RequestSpec>,
    vars: BTreeMap<String, String>,
    selected: usize,
    is_loading: bool,
    last_report: Option<ExecutionReport>,
    last_error: Option<String>,
    using_starter: bool,
}

impl FerroApp {
    fn new(root: PathBuf) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Runtime::new().expect("Failed to start Tokio runtime"),
        );
        let mut app = Self {
            root,
            runtime,
            requests: Vec::new(),
            vars: BTreeMap::new(),
            selected: 0,
            is_loading: false,
            last_report: None,
            last_error: None,
            using_starter: false,
        };
        app.reload();
        app
    }

    fn reload(&mut self) {
        match discover_collections(&self.root) {
            Ok((fvars, cols)) => {
                self.vars = load_merged_vars(&self.root, None, &fvars).unwrap_or_default();
                self.requests = cols.into_iter().flat_map(|c| c.requests).collect();
                self.using_starter = false;
                self.last_error = None;
                if self.requests.is_empty() {
                    let starter_path = self.root.join("00-starter.http");
                    match parse_http_file(&starter_path, STARTER_HTTP) {
                        Ok((_, starter_requests)) if !starter_requests.is_empty() => {
                            self.requests = starter_requests;
                            self.using_starter = true;
                        }
                        Ok(_) => {
                            self.last_error = Some(format!(
                                "No .http files found in {}. Add requests and press Ctrl+R.",
                                self.root.display()
                            ));
                        }
                        Err(e) => self.last_error = Some(format!("Starter sample failed: {e}")),
                    }
                }
                if self.selected >= self.requests.len() {
                    self.selected = 0;
                }
            }
            Err(e) => self.last_error = Some(format!("Workspace load failed: {e}")),
        }
    }

    fn trigger_send(&mut self, cx: &mut Context<Self>) {
        let Some(spec) = self.requests.get(self.selected).cloned() else { return };
        let vars = self.vars.clone();
        let rt = self.runtime.clone();
        self.is_loading = true;
        self.last_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    rt.block_on(async move {
                        let client = build_http_client(30)?;
                        execute_request(&client, &spec, &vars).await
                    })
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.is_loading = false;
                match result {
                    Ok(report) => {
                        app.vars.extend(report.captured_vars.clone());
                        app.last_report = Some(report);
                    }
                    Err(e) => app.last_error = Some(format!("{e:#}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn copy_selected_as_curl(&self, cx: &mut Context<Self>) {
        if let Some(spec) = self.requests.get(self.selected) {
            let cmd = format_as_curl(spec, &self.vars);
            cx.write_to_clipboard(ClipboardItem::new_string(cmd));
        }
    }

    fn method_color(method: &str) -> u32 {
        match method {
            "GET" => 0x3fb950,
            "POST" => 0xd29922,
            "PUT" | "PATCH" => 0x58a6ff,
            "DELETE" => 0xf85149,
            _ => 0x8b949e,
        }
    }
}

impl Render for FerroApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.requests.get(self.selected).cloned();
        let sidebar_label = if self.using_starter {
            format!("STARTER SAMPLE ({})", self.requests.len())
        } else {
            format!("COLLECTIONS ({})", self.requests.len())
        };
        let workspace_hint = if self.using_starter {
            format!(
                "Built-in samples shown. Add .http files in {} and press Ctrl+R.",
                self.root.display()
            )
        } else {
            format!("Workspace: {}. Press Ctrl+R to reload.", self.root.display())
        };

        let sidebar = div()
            .w(px(280.0))
            .h_full()
            .bg(rgb(0x161b22))
            .border_r_1()
            .border_color(rgb(0x30363d))
            .flex()
            .flex_col()
            .p_3()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x8b949e))
                    .child(sidebar_label),
            )
            .children(self.requests.iter().enumerate().map(|(idx, req)| {
                let is_sel = idx == self.selected;
                let bg = if is_sel { rgb(0x1f6feb) } else { rgb(0x161b22) };
                div()
                    .id(("req-row", idx))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(bg)
                    .flex()
                    .gap_2()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = idx;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(48.0))
                            .text_xs()
                            .text_color(rgb(Self::method_color(req.method.as_str())))
                            .child(req.method.as_str()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_sm()
                            .text_color(rgb(0xe6edf3))
                            .child(req.name.clone()),
                    )
            }))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(0x8b949e))
                    .child(workspace_hint),
            );

        let top_bar = div()
            .h(px(52.0))
            .px_4()
            .border_b_1()
            .border_color(rgb(0x30363d))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_sm()
                            .text_color(rgb(
                                current.as_ref().map(|r| Self::method_color(r.method.as_str())).unwrap_or(0x8b949e)
                            ))
                            .child(current.as_ref().map(|r| r.method.as_str()).unwrap_or("---")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_sm()
                            .text_color(rgb(0xe6edf3))
                            .child(
                                current
                                    .as_ref()
                                    .map(|r| r.url.clone())
                                    .unwrap_or_else(|| format!("No requests in {}", self.root.display())),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_2()
                    .child(
                        div()
                            .id("copy-curl-btn")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x21262d))
                            .border_1()
                            .border_color(rgb(0x30363d))
                            .text_sm()
                            .text_color(rgb(0xe6edf3))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.copy_selected_as_curl(cx)))
                            .child("Copy as cURL"),
                    )
                    .child(
                        div()
                            .id("send-btn")
                            .px_4()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x238636))
                            .text_sm()
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_send(cx)))
                            .child(if self.is_loading { "Sending..." } else { "Send (Ctrl+Enter)" }),
                    ),
            );

        let response_pane = if let Some(err) = &self.last_error {
            div().p_4().text_color(rgb(0xf85149)).child(SharedString::from(err.clone()))
        } else if let Some(rep) = &self.last_report {
            let status_color = if rep.status_code < 300 { 0x3fb950 } else if rep.status_code < 400 { 0xd29922 } else { 0xf85149 };
            div()
                .flex_1()
                .flex()
                .flex_col()
                .p_4()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .gap_4()
                        .text_sm()
                        .child(div().text_color(rgb(status_color)).child(format!("HTTP {}", rep.status_code)))
                        .child(div().text_color(rgb(0x8b949e)).child(format!("{} ms", rep.latency_ms)))
                        .child(div().text_color(rgb(0x8b949e)).child(format!("{} bytes", rep.response_bytes))),
                )
                .children(rep.assertions.iter().map(|a| {
                    let c = if a.passed { 0x3fb950 } else { 0xf85149 };
                    div()
                        .text_xs()
                        .text_color(rgb(c))
                        .child(format!("[{}] {} (actual={})", if a.passed { "PASS" } else { "FAIL" }, a.raw, a.actual))
                }))
                .child(
                    div()
                        .flex_1()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(0x0d1117))
                        .border_1()
                        .border_color(rgb(0x30363d))
                        .text_xs()
                        .text_color(rgb(0xc9d1d9))
                        .child(pretty_print_json_or_raw(&rep.response_body)),
                )
        } else if self.requests.is_empty() {
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xf85149))
                        .child(format!("No .http files found in {}", self.root.display())),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x8b949e))
                        .child("Create requests/demo.http (or run: ferrohttp import curl \"https://example.com\" -o requests/demo.http) and press Ctrl+R."),
                )
        } else {
            div()
                .p_4()
                .text_sm()
                .text_color(rgb(0x8b949e))
                .child("Press Send (Ctrl+Enter / Cmd+Enter) to run the selected request. Up/Down switches requests, Ctrl+R reloads .http files.")
        };

        div()
            .size_full()
            .bg(rgb(0x0d1117))
            .flex()
            .on_action(cx.listener(|this, _: &SendRequest, _, cx| this.trigger_send(cx)))
            .on_action(cx.listener(|this, _: &CopyAsCurl, _, cx| this.copy_selected_as_curl(cx)))
            .on_action(cx.listener(|this, _: &ReloadWorkspace, _, cx| {
                this.reload();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NextRequest, _, cx| {
                if !this.requests.is_empty() {
                    this.selected = (this.selected + 1) % this.requests.len();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &PrevRequest, _, cx| {
                if !this.requests.is_empty() {
                    this.selected = (this.selected + this.requests.len() - 1) % this.requests.len();
                    cx.notify();
                }
            }))
            .on_action(|_: &Quit, _, cx| cx.quit())
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(top_bar)
                    .child(response_pane),
            )
    }
}

fn has_requests(root: &Path) -> bool {
    discover_collections(root)
        .map(|(_, cols)| cols.iter().any(|c| !c.requests.is_empty()))
        .unwrap_or(false)
}

fn resolve_root(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(path) = explicit {
        return path;
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if has_requests(&cwd) {
        return cwd;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if has_requests(dir) {
                return dir.to_path_buf();
            }
        }
    }
    cwd
}

fn main() {
    let root = resolve_root(std::env::args().nth(1).map(PathBuf::from));

    gpui_platform::application().run(move |cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("cmd-enter", SendRequest, None),
            KeyBinding::new("ctrl-enter", SendRequest, None),
            KeyBinding::new("cmd-shift-c", CopyAsCurl, None),
            KeyBinding::new("ctrl-shift-c", CopyAsCurl, None),
            KeyBinding::new("cmd-r", ReloadWorkspace, None),
            KeyBinding::new("ctrl-r", ReloadWorkspace, None),
            KeyBinding::new("down", NextRequest, None),
            KeyBinding::new("up", PrevRequest, None),
            KeyBinding::new("cmd-q", Quit, None),
        ]);

        let bounds = Bounds::centered(None, size(px(1160.0), px(740.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| cx.new(|_| FerroApp::new(root.clone())),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
