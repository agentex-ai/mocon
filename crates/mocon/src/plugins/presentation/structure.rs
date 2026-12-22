use super::{
    chart_edit,
    order::{Index, MAX_SLIDES, replace_spans},
};
use crate::plugins::office::template::{MAX_PACKAGE_XML, read_part};
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{NsReader, escape::escape, events::Event, name::ResolveResult};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read as _},
    ops::Range,
};
use zip::{ZipArchive, result::ZipError};

const PRESENTATION: &str = "ppt/presentation.xml";
const ROOT_RELS: &str = "_rels/.rels";
const TYPES: &str = "[Content_Types].xml";
const RELATIONSHIPS: &[u8] = b"http://schemas.openxmlformats.org/package/2006/relationships";
const CONTENT_TYPES: &[u8] = b"http://schemas.openxmlformats.org/package/2006/content-types";
const APP_PROPERTIES: &[u8] =
    b"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";

pub(in crate::plugins) struct Plan {
    pub changed: BTreeMap<String, Vec<u8>>,
    pub omitted: BTreeSet<String>,
}

struct Relations {
    path: String,
    bytes: Vec<u8>,
    links: Vec<Link>,
}

pub(in crate::plugins) struct Link {
    pub id: String,
    pub kind: String,
    pub target: Option<String>,
    suffix: String,
    span: Range<usize>,
}

pub(in crate::plugins) fn plan(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    delete: &[usize],
    order: Option<&[usize]>,
    duplicate: &[usize],
    charts: &[chart_edit::Edit],
) -> Result<Plan> {
    let names: BTreeSet<String> = archive.file_names().map(str::to_owned).collect();
    let requested: BTreeSet<usize> = delete.iter().copied().collect();
    ensure!(requested.len() == delete.len(), "同一张幻灯片只可删除一次");
    let presentation = read_part(&mut archive.by_name(PRESENTATION)?)?;
    let index = Index::read(&presentation)?;
    let (mut presentation, removed_ids) = if requested.is_empty() {
        (presentation, BTreeSet::new())
    } else {
        index.remove(&presentation, &requested)?
    };
    let mut pages: Vec<_> = (1..=index.count())
        .filter(|page| !requested.contains(page))
        .collect();
    let count = pages.len() + duplicate.len();
    ensure!(count <= MAX_SLIDES, "复制后幻灯片页数超过处理预算");
    if let Some(order) = order {
        let positions: BTreeMap<_, _> = pages
            .iter()
            .copied()
            .enumerate()
            .map(|(rank, page)| (page, rank + 1))
            .collect();
        let ranks: Vec<_> = order
            .iter()
            .map(|page| {
                positions
                    .get(page)
                    .copied()
                    .context("新页序只能引用保留的原页码")
            })
            .collect::<Result<_>>()?;
        if let Some(updated) = Index::read(&presentation)?.reorder(&presentation, &ranks)? {
            presentation = updated;
        }
        pages = order.to_vec();
    }
    let mut changed = BTreeMap::new();
    let mut graph = BTreeMap::new();
    for name in &names {
        if let Some(owner) = relationship_owner(name) {
            let bytes = read_part(&mut archive.by_name(name)?)?;
            let links = read_links(&bytes, &owner, &names)?;
            graph.insert(
                owner,
                Relations {
                    path: name.clone(),
                    bytes,
                    links,
                },
            );
        }
    }

    let manifest = graph
        .get_mut(PRESENTATION)
        .context("演示文稿缺少幻灯片关系表")?;
    let deleted = manifest.remove(&mut changed, |link| removed_ids.contains(&link.id));
    ensure!(
        deleted.len() == removed_ids.len(),
        "待删幻灯片与演示文稿关系表不一致"
    );
    let mut slides = BTreeSet::new();
    for link in deleted {
        ensure!(link.kind.ends_with("/slide"), "待删幻灯片的关系类型无效");
        let slide = link
            .target
            .filter(|part| names.contains(part))
            .context("找不到待删除的幻灯片部件")?;
        ensure!(slides.insert(slide), "不同页码指向同一待删部件");
    }

    let mut roots = slides.clone();
    let mut properties = None;
    if let Some(root) = graph.get_mut("") {
        // A package thumbnail can still display a deleted or relocated cover.
        if !requested.is_empty() || (!duplicate.is_empty() && pages.first() != Some(&1)) {
            roots.extend(
                root.remove(&mut changed, |link| {
                    link.kind.ends_with("/metadata/thumbnail")
                })
                .into_iter()
                .filter_map(|link| link.target),
            );
        }
        properties = root
            .links
            .iter()
            .find(|link| link.kind.ends_with("/extended-properties"))
            .and_then(|link| link.target.clone());
    }

    // A part shared with the rest of the deck stays reachable, including layouts, media and chart data.
    let candidates = reachable(&graph, roots);
    let keep = reachable(
        &graph,
        names
            .iter()
            .chain(graph.keys())
            .filter(|name| !candidates.contains(*name) && relationship_owner(name).is_none())
            .cloned()
            .chain([String::new(), PRESENTATION.to_owned(), TYPES.to_owned()]),
    );
    ensure!(
        slides.is_disjoint(&keep),
        "待删幻灯片仍被其他保留页或演示部件引用"
    );
    let mut omitted = BTreeSet::new();
    for name in candidates.difference(&keep) {
        if names.contains(name) {
            omitted.insert(name.clone());
        }
        if let Some(relations) = graph.get(name) {
            omitted.insert(relations.path.clone());
        }
    }
    if !charts.is_empty() {
        let index = Index::read(&presentation)?;
        for edit in charts {
            let position = pages
                .iter()
                .position(|page| *page == edit.slide)
                .context("只能更新保留原页上的图表")?;
            update_chart(
                archive,
                &graph,
                &omitted,
                &mut changed,
                index.relationship(position + 1)?,
                edit,
            )
            .map_err(|error| {
                anyhow::anyhow!("第 {} 页第 {} 张图表：{error:#}", edit.slide, edit.chart)
            })?;
        }
    }
    if requested.is_empty() && duplicate.is_empty() {
        if order.is_some() {
            changed.insert(PRESENTATION.to_owned(), presentation);
        }
        return Ok(Plan { changed, omitted });
    }
    let types = read_part(&mut archive.by_name(TYPES)?)?;
    let mut copied_parts = BTreeMap::new();
    if !duplicate.is_empty() {
        let index = Index::read(&presentation)?;
        let positions: BTreeMap<_, _> = pages
            .into_iter()
            .enumerate()
            .map(|(rank, page)| (page, rank + 1))
            .collect();
        let manifest = &graph[PRESENTATION];
        let xml = changed.remove(&manifest.path);
        let bytes = xml.as_deref().unwrap_or(&manifest.bytes);
        let links = read_links(bytes, PRESENTATION, &names)?;
        let mut ids: BTreeSet<_> = links.iter().map(|link| link.id.clone()).collect();
        let mut next = 1..;
        let mut insert = String::new();
        let mut inserted = BTreeMap::<_, Vec<_>>::new();
        let mut claimed: BTreeSet<_> = names.iter().map(|name| name.to_ascii_lowercase()).collect();
        ensure!(claimed.len() == archive.len(), "PPTX 含重复部件名称");
        let max_claimed = MAX_SLIDES + omitted.len();
        let mut budget = MAX_PACKAGE_XML as u64;
        for &page in duplicate {
            let position = *positions.get(&page).context("只能复制保留的原页码")?;
            let id = index.relationship(position)?;
            let link = links
                .iter()
                .find(|link| link.id == id && link.kind.ends_with("/slide"))
                .context("找不到要复制的幻灯片关系")?;
            let source = link.target.as_deref().context("幻灯片关系没有内部目标")?;
            let remap = copy_names(&graph, source, &mut claimed, max_claimed)?;
            for (part, name) in &remap {
                let data = if let Some(data) = changed.get(part) {
                    ensure!(data.len() as u64 <= budget, "复制部件超出解压预算");
                    data.clone()
                } else {
                    read_binary(archive, part, budget)?
                };
                budget = budget
                    .checked_sub(data.len() as u64)
                    .context("复制部件超出解压预算")?;
                changed.insert(name.clone(), data);
                if let Some(relations) = graph.get(part) {
                    let mut patches = Vec::new();
                    for child in &relations.links {
                        if let Some(target) = child.target.as_ref().and_then(|part| remap.get(part))
                        {
                            let target = part_uri(name, target)? + &child.suffix;
                            patches.push((
                                child.span.clone(),
                                relationship_xml(&child.id, &child.kind, &target).into_bytes(),
                            ));
                        }
                    }
                    let data = replace_spans(&relations.bytes, patches);
                    budget = budget
                        .checked_sub(data.len() as u64)
                        .context("复制部件超出解压预算")?;
                    changed.insert(relationship_part(name), data);
                }
                copied_parts
                    .entry(part.clone())
                    .or_insert_with(Vec::new)
                    .push(name.clone());
            }
            let new_id = next
                .by_ref()
                .map(|number| format!("rId{number}"))
                .find(|id| ids.insert(id.clone()))
                .context("没有可用的关系编号")?;
            insert.push_str(&relationship_xml(
                &new_id,
                &link.kind,
                &part_uri(PRESENTATION, &remap[source])?,
            ));
            inserted.entry(position).or_default().push(new_id);
        }
        let at = links.last().context("演示文稿缺少幻灯片关系")?.span.end;
        changed.insert(
            manifest.path.clone(),
            replace_spans(bytes, vec![(at..at, insert.into_bytes())]),
        );
        presentation = index.insert_copies(&presentation, &inserted)?;
    }
    changed.insert(PRESENTATION.to_owned(), presentation);
    changed.insert(
        TYPES.to_owned(),
        edit_overrides(&types, &omitted, &names, &copied_parts)?,
    );

    if let Some(path) = properties.or_else(|| {
        names
            .contains("docProps/app.xml")
            .then(|| "docProps/app.xml".into())
    }) {
        match archive.by_name(&path) {
            Ok(mut entry) => {
                let xml = read_part(&mut entry)?;
                changed.insert(path, refresh_properties(&xml, count)?);
            }
            Err(ZipError::FileNotFound) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(Plan { changed, omitted })
}

fn update_chart(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    graph: &BTreeMap<String, Relations>,
    omitted: &BTreeSet<String>,
    changed: &mut BTreeMap<String, Vec<u8>>,
    slide_id: &str,
    edit: &chart_edit::Edit,
) -> Result<()> {
    let target = |owner: &str, id: &str, kind: &str| {
        link_target(
            graph
                .get(owner)
                .map_or(&[], |relations| relations.links.as_slice()),
            id,
            kind,
        )
    };
    let slide = target(PRESENTATION, slide_id, "/slide")?;
    let xml = read_part(&mut archive.by_name(slide)?)?;
    let ids = chart_edit::chart_ids(&xml)?;
    let id = ids
        .get(edit.chart - 1)
        .context("页内图表编号超出范围")?
        .as_deref()
        .context("该位置是扩展图表，请在 PowerPoint 中编辑其数据")?;
    let chart = target(slide, id, "/chart")?;
    let unique = |target: &str| {
        graph
            .values()
            .filter(|rels| !omitted.contains(&rels.path))
            .flat_map(|rels| &rels.links)
            .filter(|link| link.target.as_deref() == Some(target))
            .take(2)
            .count()
            == 1
    };
    ensure!(
        unique(chart) && !changed.contains_key(chart),
        "图表部件被多个位置共用"
    );
    let xml = read_part(&mut archive.by_name(chart)?)?;
    let patch = chart_edit::patch_chart(&xml, edit)?;
    if let Some((id, changes)) = patch.workbook {
        let path = target(chart, &id, "/package")?;
        ensure!(
            unique(path) && !changed.contains_key(path),
            "数据工作簿被多个图表共用"
        );
        let bytes = read_binary(archive, path, MAX_PACKAGE_XML as u64)?;
        changed.insert(
            path.to_owned(),
            chart_edit::patch_workbook(&bytes, changes)?,
        );
    }
    changed.insert(chart.to_owned(), patch.xml);
    Ok(())
}

pub(in crate::plugins) fn describe_slide(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    slide_id: &str,
) -> Result<serde_json::Value> {
    let names = archive.file_names().map(str::to_owned).collect();
    let relations = |archive: &mut ZipArchive<_>, owner: &str| -> Result<Vec<Link>> {
        let path = relationship_part(owner);
        match archive.by_name(&path) {
            Ok(mut part) => read_links(&read_part(&mut part)?, owner, &names),
            Err(ZipError::FileNotFound) => Ok(Vec::new()),
            Err(error) => Err(error.into()),
        }
    };
    let manifest = relations(archive, PRESENTATION)?;
    let slide = link_target(&manifest, slide_id, "/slide")?;
    let ids = chart_edit::chart_ids(&read_part(&mut archive.by_name(slide)?)?)?;
    if ids.is_empty() {
        return Ok(serde_json::json!({"chart_count":0,"charts":[]}));
    }
    let links = relations(archive, slide)?;
    let mut charts = Vec::new();
    // ponytail: one slide at a time, with a compact summary of the first 16 charts.
    for (index, id) in ids.iter().take(16).enumerate() {
        let chart = index + 1;
        if let Some(id) = id {
            let target = link_target(&links, id, "/chart")?;
            charts.push(chart_edit::describe(
                &read_part(&mut archive.by_name(target)?)?,
                chart,
            )?);
        } else {
            charts.push(serde_json::json!({"chart":chart,"extended":true}));
        }
    }
    Ok(serde_json::json!({"chart_count":ids.len(),"charts":charts}))
}

fn link_target<'a>(links: &'a [Link], id: &str, kind: &str) -> Result<&'a str> {
    links
        .iter()
        .find(|link| link.id == id && link.kind.ends_with(kind))
        .and_then(|link| link.target.as_deref())
        .context("缺少图表所需的内部文件")
}

fn read_binary(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
    budget: u64,
) -> Result<Vec<u8>> {
    let mut part = archive
        .by_name(path)
        .with_context(|| format!("找不到 PPTX 部件 {path}"))?;
    ensure!(part.size() <= budget, "PPTX 部件超出解压预算");
    let mut bytes = Vec::new();
    part.by_ref().take(budget + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= budget, "PPTX 部件超出解压预算");
    Ok(bytes)
}

impl Relations {
    fn remove(
        &mut self,
        changed: &mut BTreeMap<String, Vec<u8>>,
        mut remove: impl FnMut(&Link) -> bool,
    ) -> Vec<Link> {
        let (deleted, retained): (Vec<_>, Vec<_>) =
            self.links.drain(..).partition(|link| remove(link));
        self.links = retained;
        if !deleted.is_empty() {
            changed.insert(
                self.path.clone(),
                replace_spans(
                    &self.bytes,
                    deleted
                        .iter()
                        .map(|link| (link.span.clone(), Vec::new()))
                        .collect(),
                ),
            );
        }
        deleted
    }
}

fn relationship_owner(name: &str) -> Option<String> {
    if name == ROOT_RELS {
        return Some(String::new());
    }
    let (dir, part) = name
        .rsplit_once("/_rels/")
        .map_or_else(|| name.strip_prefix("_rels/").map(|part| ("", part)), Some)?;
    let part = part
        .strip_suffix(".rels")
        .filter(|part| !part.is_empty() && !part.contains('/'))?;
    Some(if dir.is_empty() {
        part.to_owned()
    } else {
        format!("{dir}/{part}")
    })
}

pub(in crate::plugins) fn relationship_part(owner: &str) -> String {
    owner.rsplit_once('/').map_or_else(
        || format!("_rels/{owner}.rels"),
        |(dir, file)| format!("{dir}/_rels/{file}.rels"),
    )
}

fn copy_names(
    graph: &BTreeMap<String, Relations>,
    source: &str,
    claimed: &mut BTreeSet<String>,
    max_claimed: usize,
) -> Result<BTreeMap<String, String>> {
    let mut pending = vec![source];
    let mut remap = BTreeMap::new();
    while let Some(part) = pending.pop() {
        if remap.contains_key(part) {
            continue;
        }
        let (stem, extension) = part.rsplit_once('.').context("待复制部件缺少扩展名")?;
        let stem = stem.trim_end_matches(|ch: char| ch.is_ascii_digit());
        let name = (1..)
            .map(|index| format!("{stem}{index}.{extension}"))
            .find(|name| {
                !claimed.contains(&name.to_ascii_lowercase())
                    && !claimed.contains(&relationship_part(name).to_ascii_lowercase())
            })
            .context("待复制部件缺少可用名称")?;
        claimed.insert(name.to_ascii_lowercase());
        if let Some(relations) = graph.get(part) {
            claimed.insert(relationship_part(&name).to_ascii_lowercase());
            for link in &relations.links {
                match link.kind.rsplit('/').next().unwrap_or_default() {
                    "comment" | "comments" => bail!("请先移除要复制页上的审阅批注"),
                    // Layouts, masters, media, and links to other slides remain shared.
                    "notesSlide" | "chart" | "chartEx" | "chartStyle" | "chartColorStyle"
                    | "chartUserShapes" | "package" | "oleObject" | "diagramData"
                    | "diagramDrawing" | "diagramLayout" | "diagramColors"
                    | "diagramQuickStyle" => {
                        if let Some(target) = link.target.as_deref() {
                            pending.push(target);
                        }
                    }
                    _ => {}
                }
            }
        }
        ensure!(claimed.len() <= max_claimed, "复制部件数量超过处理预算");
        remap.insert(part.to_owned(), name);
    }
    Ok(remap)
}

fn part_uri(owner: &str, target: &str) -> Result<String> {
    let mut target: Vec<_> = target.split('/').collect();
    let file = target.pop().context("PPTX 部件没有文件名")?;
    let base = owner.rsplit_once('/').map(|(dir, _)| dir);
    let base: Vec<_> = base.into_iter().flat_map(|dir| dir.split('/')).collect();
    let common = base.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let mut url = url::Url::parse("https://opc.invalid/")?;
    url.path_segments_mut()
        .unwrap()
        .extend(target[common..].iter().copied().chain([file]));
    Ok("../".repeat(base.len() - common) + url.path().trim_start_matches('/'))
}

fn relationship_xml(id: &str, kind: &str, target: &str) -> String {
    let ns = std::str::from_utf8(RELATIONSHIPS).unwrap();
    format!(
        r#"<Relationship xmlns="{ns}" Id="{}" Type="{}" Target="{}"/>"#,
        escape(id),
        escape(kind),
        escape(target),
    )
}

pub(in crate::plugins) fn read_links(
    bytes: &[u8],
    owner: &str,
    names: &BTreeSet<String>,
) -> Result<Vec<Link>> {
    let mut reader = NsReader::from_reader(bytes);
    let mut links = Vec::new();
    loop {
        let start = reader.buffer_position() as usize;
        let (namespace, event) = reader.read_resolved_event()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(tag) | Event::Empty(tag)
                if tag.local_name().as_ref() == b"Relationship"
                    && bound(&namespace, RELATIONSHIPS) =>
            {
                let decoder = reader.decoder();
                let id = tag
                    .try_get_attribute("Id")?
                    .context("PPTX 关系缺少 Id")?
                    .decode_and_unescape_value(decoder)?
                    .into_owned();
                let kind = tag
                    .try_get_attribute("Type")?
                    .context("PPTX 关系缺少类型")?
                    .decode_and_unescape_value(decoder)?
                    .into_owned();
                let (target, suffix) = if tag
                    .try_get_attribute("TargetMode")?
                    .is_some_and(|mode| mode.value.as_ref() == b"External")
                {
                    (None, String::new())
                } else {
                    let target = tag
                        .try_get_attribute("Target")?
                        .context("PPTX 关系缺少目标")?
                        .decode_and_unescape_value(decoder)?;
                    (
                        Some(part_target(owner, &target, names)?),
                        target
                            .find(['#', '?'])
                            .map_or("", |index| &target[index..])
                            .to_owned(),
                    )
                };
                if !empty {
                    reader.read_to_end(tag.name())?;
                }
                links.push(Link {
                    id,
                    kind,
                    target,
                    suffix,
                    span: start..reader.buffer_position() as usize,
                });
            }
            Event::DocType(_) => bail!("PPTX 关系表含不支持的 XML 文档类型"),
            Event::Eof => return Ok(links),
            _ => {}
        }
    }
}

fn part_target(owner: &str, target: &str, names: &BTreeSet<String>) -> Result<String> {
    let path = target.split(['#', '?']).next().unwrap_or_default();
    if path.is_empty() {
        return Ok(owner.to_owned());
    }
    ensure!(
        !path.contains(['\\', ':']),
        "PPTX 的内部关系目标无效：{target}"
    );
    let mut parts = Vec::new();
    if !path.starts_with('/')
        && let Some((dir, _)) = owner.rsplit_once('/')
    {
        parts.extend(dir.split('/'));
    }
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop().context("PPTX 关系目标越过根目录")?;
            }
            name => parts.push(name),
        }
    }
    let path = parts.join("/");
    if !names.contains(&path) && path.contains('%') {
        // OPC targets may use escaped UTF-8 even when the ZIP member is stored with a literal name.
        let mut encoded = path.bytes();
        let mut decoded = Vec::with_capacity(path.len());
        while let Some(byte) = encoded.next() {
            if byte == b'%' {
                let hex = |ch: Option<u8>| ch.and_then(|ch| (ch as char).to_digit(16));
                let value = (hex(encoded.next()).context("无效的 PPTX 部件地址")? * 16
                    + hex(encoded.next()).context("无效的 PPTX 部件地址")?)
                    as u8;
                ensure!(
                    !matches!(value, b'/' | b'\\' | 0),
                    "PPTX 部件地址含无效转义"
                );
                decoded.push(value);
            } else {
                decoded.push(byte);
            }
        }
        if let Ok(decoded) = String::from_utf8(decoded)
            && names.contains(&decoded)
        {
            return Ok(decoded);
        }
    }
    Ok(path)
}

fn reachable(
    graph: &BTreeMap<String, Relations>,
    roots: impl IntoIterator<Item = String>,
) -> BTreeSet<String> {
    let mut pending: Vec<_> = roots.into_iter().collect();
    let mut matched = BTreeSet::new();
    while let Some(part) = pending.pop() {
        if let Some(relations) = graph.get(&part).filter(|_| !matched.contains(&part)) {
            pending.extend(
                relations
                    .links
                    .iter()
                    .filter_map(|link| link.target.clone()),
            );
        }
        matched.insert(part);
    }
    matched
}

fn edit_overrides(
    xml: &[u8],
    omitted: &BTreeSet<String>,
    names: &BTreeSet<String>,
    copies: &BTreeMap<String, Vec<String>>,
) -> Result<Vec<u8>> {
    let mut reader = NsReader::from_reader(xml);
    let mut patches = Vec::new();
    loop {
        let start = reader.buffer_position() as usize;
        let (namespace, event) = reader.read_resolved_event()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(tag) | Event::Empty(tag)
                if tag.local_name().as_ref() == b"Override" && bound(&namespace, CONTENT_TYPES) =>
            {
                let part = tag
                    .try_get_attribute("PartName")?
                    .context("PPTX 内容类型缺少部件路径")?
                    .decode_and_unescape_value(reader.decoder())?;
                let part = part_target("", &part, names)?;
                if omitted.contains(&part) {
                    if !empty {
                        reader.read_to_end(tag.name())?;
                    }
                    patches.push((start..reader.buffer_position() as usize, Vec::new()));
                } else if let Some(copies) = copies.get(&part) {
                    let mime = tag
                        .try_get_attribute("ContentType")?
                        .context("PPTX 内容类型缺少格式")?
                        .decode_and_unescape_value(reader.decoder())?;
                    let ns = std::str::from_utf8(CONTENT_TYPES)?;
                    let mut insert = String::new();
                    use std::fmt::Write as _;
                    for copy in copies {
                        write!(
                            insert,
                            r#"<Override xmlns="{ns}" PartName="/{}" ContentType="{}"/>"#,
                            escape(part_uri("", copy)?),
                            escape(mime.as_ref())
                        )?;
                    }
                    if !empty {
                        reader.read_to_end(tag.name())?;
                    }
                    let end = reader.buffer_position() as usize;
                    patches.push((end..end, insert.into_bytes()));
                }
            }
            Event::DocType(_) => bail!("PPTX 内容类型表含不支持的 XML 文档类型"),
            Event::Eof => return Ok(replace_spans(xml, patches)),
            _ => {}
        }
    }
}

fn refresh_properties(xml: &[u8], count: usize) -> Result<Vec<u8>> {
    let mut reader = NsReader::from_reader(xml);
    let mut patches = Vec::new();
    loop {
        let start = reader.buffer_position() as usize;
        let (namespace, event) = reader.read_resolved_event()?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(tag) | Event::Empty(tag) if bound(&namespace, APP_PROPERTIES) => {
                match tag.local_name().as_ref() {
                    b"Slides" if !empty => {
                        let span = reader.read_to_end(tag.name())?;
                        patches.push((
                            span.start as usize..span.end as usize,
                            count.to_string().into_bytes(),
                        ));
                    }
                    // These optional summaries can contain titles or counts from the removed pages.
                    b"HeadingPairs" | b"TitlesOfParts" | b"Notes" | b"HiddenSlides" => {
                        if !empty {
                            reader.read_to_end(tag.name())?;
                        }
                        patches.push((start..reader.buffer_position() as usize, Vec::new()));
                    }
                    _ => {}
                }
            }
            Event::DocType(_) => bail!("PPTX 属性含不支持的 XML 文档类型"),
            Event::Eof => return Ok(replace_spans(xml, patches)),
            _ => {}
        }
    }
}

fn bound(namespace: &ResolveResult<'_>, target: &[u8]) -> bool {
    matches!(namespace, ResolveResult::Bound(ns) if ns.0 == target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        plugins::office::template::Edit,
        run::{Document, DocumentFormat},
    };
    use serde_json::json;
    use std::{fmt::Write as _, io::Write as _};
    use zip::{ZipWriter, write::SimpleFileOptions};

    #[test]
    fn deletion_prunes_private_notes_data_and_media_without_breaking_shared_parts() -> Result<()> {
        const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        const XML: &str = concat!(
            r#"<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:e="http://schemas.microsoft.com/office/powerpoint/2010/main">"#,
            r#"<p:sldIdLst><p:sldId id="256" r:id="A"/><p:sldId id="257" r:id="B"/><p:sldId id="258" r:id="C"/></p:sldIdLst>"#,
            r#"<p:extLst><p:ext uri="sections"><e:sectionLst><e:section name="第一节"><e:sldIdLst><e:sldId id="256"/><e:sldId id="257"/></e:sldIdLst></e:section><e:section name="第二节"><e:sldIdLst><e:sldId id="258"/></e:sldIdLst></e:section></e:sectionLst></p:ext></p:extLst></p:presentation>"#,
        );
        let relationships = |items: &[(&str, &str, &str)]| {
            let mut xml = format!(
                r#"<Relationships xmlns="{}">"#,
                std::str::from_utf8(RELATIONSHIPS).unwrap()
            );
            for (id, kind, target) in items {
                write!(
                    xml,
                    r#"<Relationship Id="{id}" Target="{target}" Type="{REL}/{kind}"/>"#
                )
                .unwrap();
            }
            xml.push_str("</Relationships>");
            xml
        };
        let fixture = |inbound: bool| -> Result<Document> {
            let mut kept = vec![
                ("img", "image", "../media/shared.png"),
                ("chart", "chart", "../charts/chart1.xml"),
            ];
            if inbound {
                kept.push(("jump", "slide", "slide2.xml"));
            }
            let parts = [
                (PRESENTATION, XML.to_owned()),
                (ROOT_RELS, relationships(&[("doc", "officeDocument", PRESENTATION), ("p", "extended-properties", "docProps/app.xml"), ("t", "metadata/thumbnail", "docProps/thumbnail.jpeg")])),
                (TYPES, r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/ppt/slides/slide2.xml" ContentType="slide"/><Override PartName="/ppt/charts/chart2.xml" ContentType="chart"/><Override PartName="/ppt/slides/slide3.xml" ContentType="slide"/></Types>"#.into()),
                ("docProps/app.xml", r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Slides>3</Slides><TitlesOfParts><Title>待删除标题</Title></TitlesOfParts><Company>青墨</Company></Properties>"#.into()),
                ("docProps/thumbnail.jpeg", "private thumbnail".into()),
                ("ppt/_rels/presentation.xml.rels", relationships(&[("A", "slide", "slides/slide1.xml"), ("B", "slide", "slides/slide2.xml"), ("C", "slide", "slides/slide3.xml")])),
                ("ppt/slides/_rels/slide1.xml.rels", relationships(&kept)),
                ("ppt/slides/_rels/slide2.xml.rels", relationships(&[("notes", "notesSlide", "../notesSlides/notesSlide2.xml"), ("img", "image", "../media/shared.png"), ("own", "image", "../media/to%20delete.png"), ("chart", "chart", "../charts/chart2.xml")])),
                ("ppt/notesSlides/_rels/notesSlide2.xml.rels", relationships(&[("slide", "slide", "../slides/slide2.xml")])),
                ("ppt/charts/_rels/chart1.xml.rels", relationships(&[("book", "package", "data/chart1.xlsx")])),
                ("ppt/charts/_rels/chart2.xml.rels", relationships(&[("book", "package", "data/chart2.xlsx")])),
                ("ppt/slides/slide1.xml", "keep page one".into()),
                ("ppt/slides/slide2.xml", "delete this text".into()),
                ("ppt/slides/slide3.xml", "keep page three".into()),
                ("ppt/notesSlides/notesSlide2.xml", "delete this note".into()),
                ("ppt/media/shared.png", "shared image".into()),
                ("ppt/media/to delete.png", "private image".into()),
                ("ppt/charts/chart1.xml", "keep chart".into()),
                ("ppt/charts/chart2.xml", "delete chart".into()),
                ("ppt/charts/data/chart1.xlsx", "keep workbook".into()),
                ("ppt/charts/data/chart2.xlsx", "delete workbook".into()),
            ];
            let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
            for (name, data) in parts {
                zip.start_file(name, SimpleFileOptions::default())?;
                zip.write_all(data.as_bytes())?;
            }
            Document::new(DocumentFormat::Pptx, zip.finish()?.into_inner())
        };
        let format = DocumentFormat::Pptx;
        let edit = Edit::from_tool(&json!({"attachment":1,"delete":[2],"order":[3,1]}), format)?;
        let source = fixture(false)?;
        let result = edit.build(&source, format)?;
        let mut archive = ZipArchive::new(Cursor::new(result.bytes.as_ref()))?;
        let names: BTreeSet<_> = archive.file_names().map(str::to_owned).collect();
        for part in [
            "ppt/slides/slide2.xml",
            "ppt/slides/_rels/slide2.xml.rels",
            "ppt/notesSlides/notesSlide2.xml",
            "ppt/notesSlides/_rels/notesSlide2.xml.rels",
            "ppt/media/to delete.png",
            "ppt/charts/chart2.xml",
            "ppt/charts/_rels/chart2.xml.rels",
            "ppt/charts/data/chart2.xlsx",
            "docProps/thumbnail.jpeg",
        ] {
            assert!(!names.contains(part), "retained deleted part {part}");
        }
        for part in [
            "ppt/slides/slide1.xml",
            "ppt/slides/slide3.xml",
            "ppt/media/shared.png",
            "ppt/charts/data/chart1.xlsx",
        ] {
            assert!(names.contains(part), "missing retained part {part}");
        }
        let read = |archive: &mut ZipArchive<_>, path| -> Result<String> {
            Ok(String::from_utf8(read_part(&mut archive.by_name(path)?)?)?)
        };
        let manifest = read(&mut archive, PRESENTATION)?;
        assert!(
            manifest.find("r:id=\"C\"").unwrap() < manifest.find("r:id=\"A\"").unwrap()
                && !manifest.contains("r:id=\"B\"")
        );
        assert!(
            manifest.find("第二节").unwrap() < manifest.find("第一节").unwrap()
                && !manifest.contains("257")
        );
        assert!(!read(&mut archive, "ppt/_rels/presentation.xml.rels")?.contains("slide2.xml"));
        assert!(!read(&mut archive, TYPES)?.contains("chart2.xml"));
        let app = read(&mut archive, "docProps/app.xml")?;
        assert!(
            app.contains("<Slides>2</Slides>")
                && app.contains("<Company>青墨</Company>")
                && !app.contains("待删除标题")
        );
        assert!(
            edit.build(&fixture(true)?, format)
                .err()
                .unwrap()
                .to_string()
                .contains("仍被其他保留页")
        );
        let invalid = Edit::from_tool(&json!({"attachment":1,"delete":[1,2,3]}), format)?;
        assert!(
            invalid
                .build(&source, format)
                .err()
                .unwrap()
                .to_string()
                .contains("至少须保留一页")
        );
        Ok(())
    }

    #[test]
    fn repeated_slide_copies_own_their_notes_chart_and_workbook() -> Result<()> {
        let slides = json!([
            {"title":"删除"},
            {"title":"样件 {{名称}}","notes":["备注 {{名称}}"],"chart":{
                "kind":"column","categories":["甲","乙"],"series":[{"name":"数据","values":[3,5]},{"name":"计划","values":[4,6]}]
            }},
            {"title":"开场"}
        ]);
        let format = DocumentFormat::Pptx;
        let source = Document::new(format, super::super::build(&slides.to_string())?)?;
        let chart_summary = crate::plugins::office::template::inspect(&source, 1, Some(2))?;
        assert_eq!(chart_summary["charts"][0]["series_count"], 2);
        assert_eq!(chart_summary["charts"][0]["series"][0]["name"], "数据");
        let edit = Edit::from_tool(
            &json!({
                "attachment":1,"duplicate":[2,2],"delete":[1],"order":[3,2],"fields":{"名称":"青墨"},
                "chart_data":[{"slide":2,"categories":["华东 & 西部","沿海"],"series":[{"name":"新数值","values":[13,15]},{}]}]
            }),
            format,
        )?;
        let result = edit.build(&source, format)?;
        let mut archive = ZipArchive::new(Cursor::new(result.bytes.as_ref()))?;
        let names = archive.file_names().map(str::to_owned).collect();
        let read = |archive: &mut ZipArchive<_>, name: &str| read_part(&mut archive.by_name(name)?);
        let index = Index::read(&read(&mut archive, PRESENTATION)?)?;
        assert_eq!(index.count(), 4);
        let links = |archive: &mut ZipArchive<_>, owner: &str| {
            read_links(
                &read_part(&mut archive.by_name(&relationship_part(owner))?)?,
                owner,
                &names,
            )
        };
        let manifest = links(&mut archive, PRESENTATION)?;
        let target = |links: &[Link], kind: &str| -> Result<String> {
            links
                .iter()
                .find(|link| link.kind.ends_with(kind))
                .and_then(|link| link.target.clone())
                .context("missing target")
        };
        let mut layouts = BTreeSet::new();
        let mut notes = BTreeSet::new();
        let mut charts = BTreeSet::new();
        let mut books = BTreeSet::new();
        for page in 1..=index.count() {
            let id = index.relationship(page)?;
            let slide = manifest
                .iter()
                .find(|link| link.id == id)
                .and_then(|link| link.target.as_deref())
                .unwrap();
            let xml = String::from_utf8(read(&mut archive, slide)?)?;
            if page == 1 {
                assert!(xml.contains("开场"));
                continue;
            }
            assert!(xml.contains("样件 青墨"));
            let slide_links = links(&mut archive, slide)?;
            layouts.insert(target(&slide_links, "/slideLayout")?);
            let note = target(&slide_links, "/notesSlide")?;
            assert!(String::from_utf8(read(&mut archive, &note)?)?.contains("备注 青墨"));
            assert_eq!(target(&links(&mut archive, &note)?, "/slide")?, slide);
            let chart = target(&slide_links, "/chart")?;
            let book = target(&links(&mut archive, &chart)?, "/package")?;
            let xml = String::from_utf8(read(&mut archive, &chart)?)?;
            for expected in [
                "<c:v>13</c:v>",
                "<c:v>4</c:v>",
                "<c:v>新数值</c:v>",
                "华东 &amp; 西部",
                r#"<c:gapWidth val="84"/>"#,
            ] {
                assert!(xml.contains(expected), "{expected}");
            }
            let data = read(&mut archive, &book)?;
            let mut workbook = ZipArchive::new(Cursor::new(&data))?;
            let worksheet = String::from_utf8(read_part(
                &mut workbook.by_name("xl/worksheets/sheet1.xml")?,
            )?)?;
            for expected in [
                r#"<c r="B2"><v>13</v></c>"#,
                r#"<c r="C2" t="n"><v>4</v></c>"#,
                "新数值",
                "华东 &amp; 西部",
            ] {
                assert!(worksheet.contains(expected), "{expected}");
            }
            let types = String::from_utf8(read(&mut archive, TYPES)?)?;
            for part in [slide, &note, &chart] {
                assert!(types.contains(&format!(r#"PartName="/{part}""#)));
            }
            assert!(archive.by_name(&book).is_ok());
            assert!(notes.insert(note) && charts.insert(chart) && books.insert(book));
        }
        assert_eq!(layouts.len(), 1);
        let invalid = Edit::from_tool(
            &json!({"attachment":1,"duplicate":[1],"delete":[1]}),
            format,
        )?;
        assert!(
            invalid
                .build(&source, format)
                .err()
                .unwrap()
                .to_string()
                .contains("只能复制保留")
        );
        Ok(())
    }
}
