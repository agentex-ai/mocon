use super::{App, RichText, egui, heading, primary};
use crate::{plugins, store::atomic_write};
use anyhow::{Context, Result, ensure};
use model_gateway::{Config, Gateway, OLLAMA_SELECTED_ROUTE, Target};
use std::{collections::BTreeSet, fs, io::ErrorKind, num::NonZeroU32, path::Path};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, TableLike, Value, value};

pub(super) struct Editor {
    alias: String,
    copy_alias: Option<String>,
    source: Option<String>,
    default_alias: String,
    original_count: usize,
    rows: Vec<Row>,
    candidates: Vec<Target>,
    local: BTreeSet<String>,
    make_default: bool,
    error: Option<String>,
}

struct Row {
    target: Target,
    original: Option<usize>,
}

impl Row {
    fn target_at(&self, index: usize) -> Target {
        let mut target = self.target.clone();
        if self.original == Some(0) && index != 0 {
            // The former primary could already receive tool calls. Implicit vision
            // stays implicit and is only available in the primary slot.
            target.tools.get_or_insert(true);
        } else if self.original != Some(0) && index == 0 {
            target.tools.get_or_insert(false);
            target.vision.get_or_insert(false);
        }
        target
    }
}

fn read_source(data: &Path) -> Result<Option<String>> {
    match fs::read_to_string(data.join("models.toml")) {
        Ok(source) => Ok(Some(source)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).context("无法读取模型配置"),
    }
}

impl Editor {
    fn open(gateway: &Gateway, source: Option<String>, alias: &str) -> Result<Self> {
        let targets = gateway.routes().get(alias).context("模型别名已变化")?;
        ensure!(gateway.generation(alias).is_none(), "请选择对话模型路由");
        let copy_alias = if alias == OLLAMA_SELECTED_ROUTE
            && source
                .as_deref()
                .unwrap_or_default()
                .parse::<DocumentMut>()?
                .get("routes")
                .and_then(Item::as_table_like)
                .is_none_or(|routes| !routes.contains_key(alias))
        {
            Some(String::new())
        } else {
            None
        };
        let rows = targets
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, target)| Row { target, original: Some(index) })
            .collect();
        Ok(Self::with_rows(gateway, source, alias.into(), copy_alias, rows))
    }

    fn with_rows(
        gateway: &Gateway,
        source: Option<String>,
        alias: String,
        copy_alias: Option<String>,
        rows: Vec<Row>,
    ) -> Self {
        let mut candidates = Vec::new();
        let mut local: BTreeSet<_> = rows.iter()
            .filter(|row| gateway.is_loopback_provider(&row.target.provider))
            .map(|row| row.target.provider.clone())
            .collect();
        for target in gateway
            .routes()
            .values()
            .flatten()
            .filter(|target| target.generation().is_none())
        {
            if gateway.is_loopback_provider(&target.provider) {
                local.insert(target.provider.clone());
            }
            let mut target = target.clone();
            target.tools.get_or_insert(false);
            target.vision.get_or_insert(false);
            if !candidates.contains(&target) {
                candidates.push(target);
            }
        }
        Self {
            alias,
            copy_alias,
            source,
            default_alias: gateway.default_route().into(),
            original_count: rows.iter().filter(|row| row.original.is_some()).count(),
            rows,
            candidates,
            local,
            make_default: false,
            error: None,
        }
    }

    fn changed(&self) -> bool {
        self.copy_alias.is_some()
            || self.rows.len() != self.original_count
            || self
                .rows
                .iter()
                .enumerate()
                .any(|(index, row)| row.original != Some(index))
    }

    fn edit_alias(&self) -> &str {
        self.copy_alias
            .as_deref()
            .map(str::trim)
            .unwrap_or(&self.alias)
    }

    fn source_after_edit(&self) -> Result<String> {
        let mut document = self
            .source
            .as_deref()
            .unwrap_or_default()
            .parse::<DocumentMut>()?;
        let alias = self.edit_alias();
        ensure!(
            !alias.is_empty() && !alias.chars().any(char::is_control),
            "请填写有效的路由别名"
        );
        if self.changed() {
            let has_default = document.contains_key("default_route");
            let routes = document
                .entry("routes")
                .or_insert(Item::Table(Table::new()))
                .as_table_like_mut()
                .context("模型路由表格式无效")?;
            let materialize_alias = !routes.contains_key(alias);
            ensure!(
                self.copy_alias.is_none() || materialize_alias,
                "模型别名已存在"
            );
            let updated = reordered_route(routes.get(alias), &self.rows)?;
            if let Some(item) = routes.get_mut(alias) {
                *item = updated;
            } else {
                routes.insert(alias, updated);
            }
            if materialize_alias && !has_default {
                // Saving a plugin alias in TOML must not change the default alias.
                document["default_route"] = value(&self.default_alias);
            }
        }
        if self.make_default {
            let mut default = Value::from(alias);
            if let Some(previous) = document.get("default_route").and_then(Item::as_value) {
                *default.decor_mut() = previous.decor().clone();
            }
            document["default_route"] = Item::Value(default);
        }
        Ok(document.to_string())
    }
}

fn fill_target(table: &mut dyn TableLike, target: &Target) {
    if !table.contains_key("provider") {
        table.insert("provider", value(&target.provider));
        table.insert("model", value(&target.model));
    }
    for (key, flag) in [("tools", target.tools), ("vision", target.vision)] {
        if let Some(flag) = flag
            && !table.contains_key(key)
        {
            table.insert(key, value(flag));
        }
    }
    if let Some(window) = target.context_window
        && !table.contains_key("context_window")
    {
        table.insert("context_window", value(i64::from(window.get())));
    }
}

fn reordered_route(previous: Option<&Item>, rows: &[Row]) -> Result<Item> {
    ensure!(!rows.is_empty(), "路由至少需要一个上游");
    if let Some(old) = previous.and_then(Item::as_array_of_tables) {
        let mut updated = old.clone();
        updated.clear();
        for (index, row) in rows.iter().enumerate() {
            let mut table = row
                .original
                .and_then(|index| old.get(index))
                .cloned()
                .unwrap_or_default();
            table.set_position(
                old.get(index.min(old.len().saturating_sub(1)))
                    .and_then(Table::position),
            );
            fill_target(&mut table, &row.target_at(index));
            updated.push(table);
        }
        return Ok(Item::ArrayOfTables(updated));
    }
    let old = previous.and_then(Item::as_array);
    ensure!(previous.is_none() || old.is_some(), "路由上游列表格式无效");
    let mut updated = old.cloned().unwrap_or_else(Array::new);
    updated.clear();
    for (index, row) in rows.iter().enumerate() {
        let target = row.target_at(index);
        if let Some(mut value) = old
            .and_then(|array| row.original.and_then(|index| array.get(index)))
            .cloned()
        {
            let table = value.as_inline_table_mut().context("路由上游格式无效")?;
            fill_target(table, &target);
            updated.push_formatted(value);
        } else {
            let mut table = InlineTable::new();
            fill_target(&mut table, &target);
            updated.push(Value::InlineTable(table));
        }
    }
    Ok(Item::Value(Value::Array(updated)))
}

fn location(local: &BTreeSet<String>, target: &Target) -> &'static str {
    if local.contains(&target.provider) {
        "本机回环"
    } else {
        "网络地址"
    }
}

fn capabilities(target: &Target, index: usize) -> String {
    let capability = if !target.tools.unwrap_or(index == 0) {
        "文本"
    } else {
        match target.vision {
            Some(true) => "工具与图片",
            None if index == 0 => "工具 · 旧首选图片规则",
            _ => "工具",
        }
    };
    target.context_window.map_or_else(
        || capability.into(),
        |window| format!("{capability} · 窗口 {window} Token"),
    )
}

impl App {
    pub(super) fn configure_provider_maintenance(
        &mut self,
        ctx: &egui::Context,
        provider: String,
        pause: bool,
    ) {
        let home = self.devices.local_home();
        let Some(gateway) = self.gateway.as_ref().filter(|_| {
            (self.execution_lock.is_some() || home.is_some())
                && self.provider_maintenance_save.is_none()
        }) else {
            return;
        };

        let expected = gateway.paused_providers().clone();
        let mut paused = expected.clone();
        if pause {
            paused.insert(provider);
        } else {
            paused.remove(&provider);
        }
        if let Some(home) = home {
            self.provider_maintenance_save = Some(self.runtime.spawn(async move {
                home.configure_provider_maintenance(expected, paused).await
            }));
            ctx.request_repaint();
        } else {
            let result = plugins::save_provider_maintenance(&self.root, gateway, &expected, paused);
            self.finish_provider_maintenance(result);
        }
    }

    pub(super) fn poll_provider_maintenance(&mut self, ctx: &egui::Context) {
        let Some(task) = self.provider_maintenance_save.as_ref() else {
            return;
        };
        if !task.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        let task = self.provider_maintenance_save.take().unwrap();
        let result = self.runtime.block_on(task)
            .map_err(anyhow::Error::from)
            .and_then(|result| result)
            .and_then(|paused| {
                self.gateway.as_ref().context("本机模型配置已变化")?.with_paused_providers(paused)
            });
        self.finish_provider_maintenance(result);
    }

    fn finish_provider_maintenance(&mut self, result: Result<Gateway>) {
        match result {
            Ok(gateway) => {
                self.gateway = Some(gateway);
                self.notice = Some(("供应商维护设置已保存".into(), false));
            }
            Err(error) => self.fail("无法应用供应商维护设置", error),
        }
    }

    fn editable_route_config(&self) -> Result<(&Gateway, Option<String>)> {
        ensure!(self.execution_lock.is_some(), "当前实例以只读方式打开");
        let source = read_source(&self.root)?;
        ensure!(
            self.config == source.as_deref().unwrap_or(plugins::MODEL_SAMPLE),
            "高级配置与磁盘内容不一致，请先保存修改或重新打开应用"
        );
        Ok((self.gateway.as_ref().context("模型路由不可用")?, source))
    }

    pub(super) fn start_model_route_editor(&mut self, alias: &str) {
        let result = self
            .editable_route_config()
            .and_then(|(gateway, source)| Editor::open(gateway, source, alias));
        match result {
            Ok(editor) => self.model_route_editor = Some(editor),
            Err(error) => self.fail("无法编辑模型路由", error),
        }
    }

    pub(super) fn start_catalog_route_editor(
        &mut self,
        provider: String,
        model: String,
        window: Option<NonZeroU32>,
    ) {
        match self.editable_route_config() {
            Ok((gateway, source)) => {
                let suggested = if gateway.routes().contains_key(&model) {
                    String::new()
                } else {
                    model.clone()
                };
                let target = Target {
                    provider,
                    model: model.clone(),
                    tools: Some(false),
                    vision: Some(false),
                    context_window: window,
                    image_generation: false,
                    video_generation: None,
                };
                self.model_route_editor = Some(Editor::with_rows(
                    gateway,
                    source,
                    model,
                    Some(suggested),
                    vec![Row { target, original: None }],
                ));
            }
            Err(error) => self.fail("无法添加模型路由", error),
        }
    }

    fn save_model_route(&mut self, editor: &Editor) -> Result<()> {
        ensure!(self.execution_lock.is_some(), "当前实例以只读方式打开");
        ensure!(
            read_source(&self.root)? == editor.source,
            "模型配置已变化，请重新打开编辑器"
        );
        let alias = editor.edit_alias();
        if editor.copy_alias.is_some() {
            ensure!(
                self.gateway
                    .as_ref()
                    .is_none_or(|gateway| !gateway.routes().contains_key(alias)),
                "模型别名已存在"
            );
        }
        let models = plugins::load(&self.root.join("plugins")).models;
        for row in &editor.rows {
            let name = &row.target.provider;
            let before = self
                .model_plugins
                .iter()
                .find(|plugin| plugin.provider_id() == *name);
            let current = models.iter().find(|plugin| plugin.provider_id() == *name);
            ensure!(
                before == current,
                "供应商 {name} 的模型插件已变化，请重新加载插件"
            );
        }
        let source = editor.source_after_edit()?;
        let gateway = plugins::model_gateway(&self.root, Config::parse(&source)?, &models)?;
        ensure!(
            read_source(&self.root)? == editor.source,
            "模型配置已变化，请重新打开编辑器"
        );
        atomic_write(&self.root.join("models.toml"), source.as_bytes())?;
        self.config = source;
        self.model_plugins = models;
        self.set_gateway(Some(gateway));
        if editor.make_default {
            self.model = alias.to_owned();
        }
        self.notice = Some((format!("已保存路由「{alias}」"), false));
        Ok(())
    }

    pub(super) fn show_model_route_editor(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.model_route_editor.take() else {
            return;
        };
        let from_catalog = editor.original_count == 0;
        let modal = egui::Modal::new(egui::Id::new("model-route-editor"))
            .frame(
                egui::Frame::new()
                    .fill(crate::ui::theme::paper())
                    .corner_radius(14)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 56.0).clamp(180.0, 640.0));
                let action = if from_catalog { "添加路由" } else { "编辑路由" };
                ui.label(heading(&format!("{action} · {}", editor.alias), 20.0));
                if let Some(alias) = &mut editor.copy_alias {
                    let label = ui.label("新路由别名");
                    ui.text_edit_singleline(alias).labelled_by(label.id);
                    if !from_catalog {
                        ui.label(RichText::new("ollama/local 继续跟随本机模型选择。主备设置保存到新别名。").color(crate::ui::theme::muted()));
                    }
                }
                ui.label(
                    RichText::new("按顺序选择符合本次任务能力的上游。切换后会向备选发送同一请求。")
                        .color(crate::ui::theme::muted()),
                );
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 225.0).clamp(100.0, 470.0))
                    .show(ui, |ui| {
                        let count = editor.rows.len();
                        let mut move_to = None;
                        let mut remove = None;
                        for (index, row) in editor.rows.iter_mut().enumerate() {
                            let target = row.target_at(index);
                            ui.push_id(
                                (row.original, &target.provider, &target.model),
                                |ui| {
                                    ui.label(heading(
                                        &format!(
                                            "{} · {} / {}",
                                            if index == 0 { "首选" } else { "备选" },
                                            target.provider,
                                            target.model
                                        ),
                                        15.0,
                                    ));
                                    if from_catalog {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.checkbox(row.target.tools.get_or_insert(false), "工具调用");
                                            ui.checkbox(row.target.vision.get_or_insert(false), "图片输入");
                                        });
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · {}",
                                                location(&editor.local, &target),
                                                capabilities(&target, index)
                                            ))
                                            .color(crate::ui::theme::muted()),
                                        );
                                        if ui
                                            .add_enabled(index > 0, egui::Button::new("上移"))
                                            .clicked()
                                        {
                                            move_to = Some((index, index - 1));
                                        }
                                        if ui
                                            .add_enabled(
                                                index + 1 < count,
                                                egui::Button::new("下移"),
                                            )
                                            .clicked()
                                        {
                                            move_to = Some((index, index + 1));
                                        }
                                        if ui
                                            .add_enabled(count > 1, egui::Button::new("移除"))
                                            .clicked()
                                        {
                                            remove = Some(index);
                                        }
                                    });
                                },
                            );
                        }
                        if let Some(index) = remove {
                            editor.rows.remove(index);
                        } else if let Some((from, to)) = move_to {
                            editor.rows.swap(from, to);
                        }
                        if let Some(target) = ui
                            .menu_button("添加备选", |ui| {
                                let mut available = editor
                                    .candidates
                                    .iter()
                                    .filter(|candidate| {
                                        !editor.rows.iter().any(|row| {
                                            row.target.provider == candidate.provider
                                                && row.target.model == candidate.model
                                        })
                                    })
                                    .peekable();
                                if available.peek().is_none() {
                                    ui.label("没有其它已接入的对话模型");
                                }
                                for candidate in available {
                                    if ui
                                        .button(format!(
                                            "{} / {} · {} · {}",
                                            candidate.provider,
                                            candidate.model,
                                            location(&editor.local, candidate),
                                            capabilities(candidate, 1)
                                        ))
                                        .clicked()
                                    {
                                        ui.close();
                                        return Some(candidate.clone());
                                    }
                                }
                                None
                            })
                            .inner
                            .flatten()
                        {
                            editor.rows.push(Row {
                                target,
                                original: None,
                            });
                        }
                        if editor.edit_alias() != editor.default_alias {
                            ui.checkbox(&mut editor.make_default, "设为默认模型别名");
                        } else {
                            ui.label(RichText::new("当前默认模型别名").color(crate::ui::theme::accent()));
                        }
                    });
                if let Some(error) = &editor.error {
                    ui.label(RichText::new(error).color(crate::ui::theme::red()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save = ui
                        .add_enabled(
                            !editor.edit_alias().is_empty()
                                && (editor.changed() || editor.make_default),
                            primary("保存路由", 92.0),
                        )
                        .clicked();
                    (save, ui.button("取消").clicked())
                })
                .inner
            });
        if modal.inner.0 {
            match self.save_model_route(&editor) {
                Ok(()) => return,
                Err(error) => editor.error = Some(format!("{error:#}")),
            }
        } else if modal.inner.1 || modal.should_close() {
            return;
        }
        self.model_route_editor = Some(editor);
    }
}

#[test]
fn desktop_route_editor_keeps_toml_comments_and_limits_failover_to_capable_targets() -> Result<()> {
    use super::{install_style, load_fonts};
    use axum::{Json, Router, http::StatusCode, routing::post};
    use serde_json::json;

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let mut app = App::open(root.into())?;
    let listener = app
        .runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let address = listener.local_addr()?;
    let reply =
        || async { Json(json!({"choices":[{"message":{"content":"ok"},"finish_reason":"stop"}]})) };
    let upstream = Router::new()
        .route(
            "/noisy/chat/completions",
            post(|| async { StatusCode::SERVICE_UNAVAILABLE }),
        )
        .route("/text/chat/completions", post(reply))
        .route("/steady/chat/completions", post(reply));
    let server = app
        .runtime
        .spawn(async move { axum::serve(listener, upstream).await });
    let source = format!(
        r#"# 保留全局注释
default_route = "steady" # 默认别名注释

[providers.noisy]
base_url = "http://{address}/noisy"
[providers.text]
base_url = "http://{address}/text"
[providers.steady]
base_url = "http://{address}/steady"

[[routes.review]]
# 旧首选的注释
provider = "noisy"
model = "noisy-model"
context_window = 4096

[[routes.steady]]
provider = "steady"
model = "steady-model"
context_window = 32768
tools = true
vision = true

[[routes.review]]
# 文本备选的注释
provider = "text"
model = "text-model"
"#
    );
    let path = root.join("models.toml");
    fs::write(&path, &source)?;
    let (loaded, gateway) = plugins::read_models(root, &app.model_plugins);
    app.config = loaded;
    app.set_gateway(gateway?);
    app.start_model_route_editor("review");
    let editor = app.model_route_editor.as_mut().context("缺少路由编辑器")?;
    editor.make_default = true;

    let ctx = egui::Context::default();
    install_style(&ctx, load_fonts());
    ctx.enable_accesskit();
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 900.0),
                )),
                ..Default::default()
            },
            |ctx| app.show_model_route_editor(ctx),
        )
    };
    let click = |label, output: egui::FullOutput| -> Result<_> {
        let nodes = output
            .platform_output
            .accesskit_update
            .context("缺少无障碍节点")?
            .nodes;
        let target = nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label) && !node.is_disabled())
            .with_context(|| {
                format!(
                    "缺少可用的{label}按钮：{:?}",
                    nodes
                        .iter()
                        .filter_map(|(_, node)| node
                            .label()
                            .map(|label| (label, node.is_disabled())))
                        .collect::<Vec<_>>()
                )
            })?
            .0;
        Ok(vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )])
    };
    frame(&mut app, vec![]);
    let move_up = click("上移", frame(&mut app, vec![]))?;
    frame(&mut app, move_up);
    assert_eq!(
        app.model_route_editor
            .as_ref()
            .context("编辑器提前关闭")?
            .rows[0]
            .target
            .provider,
        "text"
    );
    let add = click("添加备选", frame(&mut app, vec![]))?;
    frame(&mut app, add);
    frame(&mut app, vec![]);
    let pick = click(
        "steady / steady-model · 本机回环 · 工具与图片 · 窗口 32768 Token",
        frame(&mut app, vec![]),
    )?;
    frame(&mut app, pick);
    assert_eq!(app.model_route_editor.as_ref().unwrap().rows.len(), 3);
    let external = format!("{source}\n# 并发编辑\n");
    fs::write(&path, &external)?;
    let save = click("保存路由", frame(&mut app, vec![]))?;
    frame(&mut app, save);
    assert_eq!(fs::read_to_string(&path)?, external);
    assert!(app.model_route_editor.as_ref().unwrap().error.is_some());
    fs::write(&path, &source)?;
    let save = click("保存路由", frame(&mut app, vec![]))?;
    frame(&mut app, save);
    assert!(app.model_route_editor.is_none(), "{:?}", app.notice);
    let persisted = fs::read_to_string(&path)?;
    for comment in [
        "# 保留全局注释",
        "# 默认别名注释",
        "# 旧首选的注释",
        "# 文本备选的注释",
    ] {
        assert!(persisted.contains(comment));
    }
    let (_, reloaded) = plugins::read_models(root, &app.model_plugins);
    let reloaded = reloaded?.context("重开后缺少模型路由")?;
    assert_eq!(reloaded.default_route(), "review");
    let targets = &reloaded.routes()["review"];
    assert_eq!(
        targets
            .iter()
            .map(|target| target.provider.as_str())
            .collect::<Vec<_>>(),
        ["text", "noisy", "steady"]
    );
    assert_eq!(
        (targets[0].tools, targets[0].vision),
        (Some(false), Some(false))
    );
    assert_eq!((targets[1].tools, targets[1].vision), (Some(true), None));
    assert_eq!(
        targets[1].context_window.map(std::num::NonZeroU32::get),
        Some(4096)
    );
    assert_eq!(
        targets[2].context_window.map(std::num::NonZeroU32::get),
        Some(32768)
    );
    let response = app
        .runtime
        .block_on(reloaded.request_chat(
            json!({"model":"review","messages":[{"role":"user","content":"hi"}]}),
            false,
            None,
            |_| async { Ok(()) },
        ))
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(
        response
            .attempts
            .iter()
            .map(|attempt| attempt.provider.as_str())
            .collect::<Vec<_>>(),
        ["noisy", "steady"]
    );
    server.abort();

    let mut ollama = model_gateway::ModelPlugin::parse(
        "ollama",
        "version=1\ntitle='Ollama'\nbase_url='http://127.0.0.1:11434/v1'\n[models.qwen]\nmodel='qwen'\ntools=true\n",
    )?;
    let selection = |model| {
        serde_json::from_value(
            json!({"version":1,"base_url":"http://127.0.0.1:11434/v1/","model":model,"vision":false}),
        )
    };
    ollama.set_ollama_selection(&selection("first")?)?;
    let source_gateway =
        Gateway::new(Config::default().with_model_plugins(std::slice::from_ref(&ollama)))?;
    let mut local = Editor::open(&source_gateway, None, OLLAMA_SELECTED_ROUTE)?;
    assert!(local.copy_alias.is_some());
    local.copy_alias = Some("desk".into());
    let config = Config::parse(&local.source_after_edit()?)?;
    ollama.set_ollama_selection(&selection("second")?)?;
    let configured = Gateway::new(config.with_model_plugins(&[ollama]))?;
    assert_eq!(configured.default_route(), OLLAMA_SELECTED_ROUTE);
    assert_eq!(
        configured.routes()[OLLAMA_SELECTED_ROUTE][0].model,
        "second"
    );
    assert_eq!(configured.routes()["desk"][0].model, "first");
    Ok(())
}
