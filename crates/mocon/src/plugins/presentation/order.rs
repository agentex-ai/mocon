use super::{P, R};
use anyhow::{Context, Result, ensure};
use quick_xml::{
    NsReader,
    events::{BytesStart, Event},
    name::ResolveResult,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

const STRICT_P: &[u8] = b"http://purl.oclc.org/ooxml/presentationml/main";
const STRICT_R: &[u8] = b"http://purl.oclc.org/ooxml/officeDocument/relationships";
const P14: &[u8] = b"http://schemas.microsoft.com/office/powerpoint/2010/main";
pub(in crate::plugins) const MAX_SLIDES: usize = 2048;

#[derive(Default)]
pub(in crate::plugins) struct Index {
    slides: Vec<Slide>,
    sections: Vec<Section>,
    strict: bool,
}

struct Slide {
    id: u32,
    span: Range<usize>,
    relationship: Option<String>,
}

struct Section {
    span: Range<usize>,
    slides: Vec<Slide>,
}

impl Index {
    pub(in crate::plugins) fn read(xml: &[u8]) -> Result<Self> {
        let mut index = Self::default();
        let mut reader = NsReader::from_reader(xml);
        let mut depth = 0usize;
        let mut slide_list = false;
        let mut section_list = None;
        let mut section = None::<Section>;
        loop {
            let start = reader.buffer_position() as usize;
            let (ns, event) = reader.read_resolved_event()?;
            let main =
                matches!(ns, ResolveResult::Bound(ns) if ns.0 == P.as_bytes() || ns.0 == STRICT_P);
            let section_ns = matches!(ns, ResolveResult::Bound(ns) if ns.0 == P14);
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(tag) | Event::Empty(tag) => {
                    match tag.local_name().as_ref() {
                        b"sldIdLst" if main && depth == 1 => {
                            slide_list = !empty;
                            index.strict =
                                matches!(ns, ResolveResult::Bound(ns) if ns.0 == STRICT_P);
                        }
                        b"sectionLst" if section_ns && !empty => {
                            ensure!(
                                section_list.is_none() && index.sections.is_empty(),
                                "演示文稿有多个节列表"
                            );
                            section_list = Some(depth + 1);
                        }
                        b"section" if section_ns && section_list == Some(depth) && !empty => {
                            section = Some(Section {
                                span: start..start,
                                slides: Vec::new(),
                            });
                        }
                        b"sldId"
                            if (main && slide_list && depth == 2)
                                || (section_ns
                                    && section.is_some()
                                    && section_list.is_some_and(|list| depth == list + 2)) =>
                        {
                            let id = tag.try_get_attribute("id")?.context("幻灯片缺少编号")?;
                            let id = std::str::from_utf8(&id.value)?.parse()?;
                            let relationship = if main {
                                relationship_id(&reader, &tag)?
                            } else {
                                None
                            };
                            if !empty {
                                reader.read_to_end(tag.name())?;
                            }
                            let slide = Slide {
                                id,
                                span: start..reader.buffer_position() as usize,
                                relationship,
                            };
                            if main {
                                index.slides.push(slide);
                            } else if let Some(section) = &mut section {
                                section.slides.push(slide);
                            }
                            continue;
                        }
                        _ => {}
                    }
                    depth += usize::from(!empty);
                }
                Event::End(tag) => {
                    depth = depth.checked_sub(1).context("演示文稿 XML 结构无效")?;
                    match tag.local_name().as_ref() {
                        b"sldIdLst" if main && depth == 1 => slide_list = false,
                        b"section" if section_ns && section_list == Some(depth) => {
                            if let Some(mut section) = section.take() {
                                section.span.end = reader.buffer_position() as usize;
                                index.sections.push(section);
                            }
                        }
                        b"sectionLst" if section_ns && section_list == Some(depth + 1) => {
                            section_list = None
                        }
                        _ => {}
                    }
                }
                Event::DocType(_) => anyhow::bail!("演示文稿含不支持的 XML 文档类型"),
                Event::Eof => break,
                _ => {}
            }
        }
        ensure!(
            depth == 0 && index.count() <= MAX_SLIDES,
            "演示文稿页序无效"
        );
        Ok(index)
    }

    pub(in crate::plugins) fn count(&self) -> usize {
        self.slides.len()
    }

    pub(in crate::plugins) fn relationship(&self, page: usize) -> Result<&str> {
        page.checked_sub(1)
            .and_then(|index| self.slides.get(index))
            .and_then(|slide| slide.relationship.as_deref())
            .context("找不到指定幻灯片的关系编号")
    }

    pub(super) fn insert_copies(
        &self,
        xml: &[u8],
        copies: &BTreeMap<usize, Vec<String>>,
    ) -> Result<Vec<u8>> {
        let mut ids: BTreeSet<_> = self.slides.iter().map(|slide| slide.id).collect();
        ensure!(ids.len() == self.count(), "演示文稿含重复幻灯片编号");
        let (p, r) = if self.strict {
            (
                std::str::from_utf8(STRICT_P)?,
                std::str::from_utf8(STRICT_R)?,
            )
        } else {
            (P, R)
        };
        let p14 = std::str::from_utf8(P14)?;
        let mut next = 256..=2_147_483_647u32;
        let mut patches = Vec::new();
        for (&page, relationships) in copies {
            let slide = &self.slides[page - 1];
            let mut in_section = self
                .sections
                .iter()
                .flat_map(|section| &section.slides)
                .filter(|item| item.id == slide.id);
            let section = in_section.next();
            ensure!(in_section.next().is_none(), "多个节包含同一张幻灯片");
            let mut manifest = String::new();
            let mut section_list = String::new();
            use std::fmt::Write as _;
            for relationship in relationships {
                let id = next
                    .find(|value| ids.insert(*value))
                    .context("没有可用的幻灯片编号")?;
                write!(
                    manifest,
                    r#"<p:sldId xmlns:p="{p}" xmlns:r="{r}" id="{id}" r:id="{relationship}"/>"#
                )?;
                if section.is_some() {
                    write!(section_list, r#"<p14:sldId xmlns:p14="{p14}" id="{id}"/>"#)?;
                }
            }
            patches.push((slide.span.end..slide.span.end, manifest.into_bytes()));
            if let Some(section) = section {
                patches.push((
                    section.span.end..section.span.end,
                    section_list.into_bytes(),
                ));
            }
        }
        Ok(replace_spans(xml, patches))
    }

    pub(super) fn remove(
        &self,
        xml: &[u8],
        pages: &BTreeSet<usize>,
    ) -> Result<(Vec<u8>, BTreeSet<String>)> {
        ensure!(pages.len() < self.count(), "演示文稿至少须保留一页幻灯片");
        ensure!(
            self.slides
                .iter()
                .map(|slide| slide.id)
                .collect::<BTreeSet<_>>()
                .len()
                == self.count(),
            "演示文稿含重复幻灯片编号"
        );
        let mut patches = Vec::new();
        let mut ids = BTreeSet::new();
        let mut relationships = BTreeSet::new();
        for &page in pages {
            let slide = page
                .checked_sub(1)
                .and_then(|index| self.slides.get(index))
                .context("要删除的幻灯片页码无效")?;
            let id = slide
                .relationship
                .clone()
                .context("待删除幻灯片缺少关系编号")?;
            ensure!(relationships.insert(id), "待删除幻灯片共用同一关系编号");
            patches.push((slide.span.clone(), Vec::new()));
            ids.insert(slide.id);
        }
        for section in self
            .sections
            .iter()
            .filter(|section| !section.slides.is_empty())
        {
            if section.slides.iter().all(|slide| ids.contains(&slide.id)) {
                patches.push((section.span.clone(), Vec::new()));
            } else {
                patches.extend(
                    section
                        .slides
                        .iter()
                        .filter(|slide| ids.contains(&slide.id))
                        .map(|slide| (slide.span.clone(), Vec::new())),
                );
            }
        }
        let result = replace_spans(xml, patches);
        let mut reader = NsReader::from_reader(result.as_slice());
        loop {
            match reader.read_event()? {
                Event::Start(tag) | Event::Empty(tag) => {
                    ensure!(
                        !relationship_id(&reader, &tag)?
                            .is_some_and(|id| relationships.contains(&id)),
                        "自定义放映或其他演示设置仍引用待删除的幻灯片"
                    );
                }
                Event::Eof => return Ok((result, relationships)),
                _ => {}
            }
        }
    }

    pub(in crate::plugins) fn reorder(
        &self,
        xml: &[u8],
        order: &[usize],
    ) -> Result<Option<Vec<u8>>> {
        let message = "页序须包含每张原幻灯片一次，编号从 1 开始";
        ensure!(
            !order.is_empty() && order.len() == self.count(),
            "{message}"
        );
        let mut ranks = BTreeMap::new();
        for (rank, page) in order.iter().copied().enumerate() {
            let slide = page
                .checked_sub(1)
                .and_then(|index| self.slides.get(index))
                .context(message)?;
            ensure!(ranks.insert(slide.id, rank).is_none(), "{message}");
        }
        if order.iter().copied().eq(1..=self.count()) {
            return Ok(None);
        }
        let mut patches: Vec<_> = self
            .slides
            .iter()
            .zip(order)
            .map(|(slot, &page)| {
                (
                    slot.span.clone(),
                    xml[self.slides[page - 1].span.clone()].to_vec(),
                )
            })
            .collect();
        // ponytail: preserve section membership. An explicit move-to-section operation can reassign it.
        let mut groups = BTreeMap::new();
        let mut covered = vec![false; self.count()];
        for section in self
            .sections
            .iter()
            .filter(|section| !section.slides.is_empty())
        {
            let mut slides = BTreeMap::new();
            for slide in &section.slides {
                let rank = *ranks.get(&slide.id).context("节引用了未列出的幻灯片")?;
                ensure!(!covered[rank], "多个节包含同一张幻灯片");
                covered[rank] = true;
                slides.insert(rank, slide);
            }
            let first = *slides.first_key_value().context("节没有幻灯片")?.0;
            ensure!(
                slides.keys().copied().eq(first..first + slides.len()),
                "重排后同一节的幻灯片必须相邻"
            );
            let mut part = Vec::with_capacity(section.span.len());
            let mut start = section.span.start;
            for (slot, slide) in section.slides.iter().zip(slides.values()) {
                part.extend_from_slice(&xml[start..slot.span.start]);
                part.extend_from_slice(&xml[slide.span.clone()]);
                start = slot.span.end;
            }
            part.extend_from_slice(&xml[start..section.span.end]);
            groups.insert(first, part);
        }
        if !groups.is_empty() {
            ensure!(
                covered.into_iter().all(|page| page),
                "节列表未覆盖全部幻灯片"
            );
            patches.extend(
                self.sections
                    .iter()
                    .filter(|section| !section.slides.is_empty())
                    .zip(groups.into_values())
                    .map(|(section, part)| (section.span.clone(), part)),
            );
        }
        Ok(Some(replace_spans(xml, patches)))
    }
}

pub(in crate::plugins) fn relationship_id(
    reader: &NsReader<&[u8]>,
    tag: &BytesStart<'_>,
) -> Result<Option<String>> {
    for attribute in tag.attributes() {
        let attribute = attribute?;
        let (namespace, local) = reader.resolve_attribute(attribute.key);
        if local.as_ref() == b"id"
            && matches!(namespace, ResolveResult::Bound(ns) if ns.0 == R.as_bytes() || ns.0 == STRICT_R)
        {
            return Ok(Some(
                attribute
                    .decode_and_unescape_value(reader.decoder())?
                    .into_owned(),
            ));
        }
    }
    Ok(None)
}

pub(in crate::plugins) fn replace_spans(
    xml: &[u8],
    mut patches: Vec<(Range<usize>, Vec<u8>)>,
) -> Vec<u8> {
    patches.sort_unstable_by_key(|(span, _)| span.start);
    let mut output = Vec::with_capacity(xml.len());
    let mut start = 0;
    for (span, replacement) in patches {
        output.extend_from_slice(&xml[start..span.start]);
        output.extend_from_slice(&replacement);
        start = span.end;
    }
    output.extend_from_slice(&xml[start..]);
    output
}
