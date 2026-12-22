import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const assets = pathToFileURL(join(process.cwd(), 'pdfjs') + '/');
const types = new Set(['text', 'checkbox', 'radiobutton', 'combobox', 'listbox']);

function writable(widget, type) {
  return widget.type === type && widget.editable && !widget.hidden && !widget.password
    && Number.isInteger(widget.page) && widget.page >= 0;
}

function describe(name, widgets) {
  const first = widgets[0];
  const type = first.type;
  const options = first.items?.map(item => ({ value: item.exportValue, label: item.displayValue }))
    ?? (type === 'radiobutton' ? widgets.map(widget => ({ value: widget.exportValues })) : undefined);
  return {
    name, type, writable: types.has(type) && widgets.every(widget => writable(widget, type)),
    pages: [...new Set(widgets.filter(widget => widget.page >= 0).map(widget => widget.page + 1))],
    options, multiple: first.multipleSelection || undefined,
  };
}

function directValue(name, widgets, edit) {
  const type = widgets[0].type;
  if ((edit.action === 'text' && type === 'text') || (edit.action === 'checkbox' && type === 'checkbox')) {
    return edit.value;
  }
  if (edit.action !== 'choice' || !['radiobutton', 'combobox', 'listbox'].includes(type)) {
    throw new Error(`操作与 PDF 字段类型不符：${name}`);
  }
  const { options = [] } = describe(name, widgets);
  const values = edit.value.map(choice => {
    const matches = new Set(options.filter(option =>
      typeof option.value === 'string' && (option.value === choice || option.label === choice)
    ).map(option => option.value));
    if (!matches.size) throw new Error(`字段「${name}」没有选项「${choice}」`);
    if (matches.size > 1) throw new Error(`字段「${name}」的选项「${choice}」匹配到多个导出值，请核对字段目录`);
    return matches.values().next().value;
  });
  if (values.length > 1 && (type !== 'listbox' || !widgets.every(widget => widget.multipleSelection))) {
    throw new Error(`字段「${name}」只允许选择一项`);
  }
  return values.length === 1 ? values[0] : values;
}

function populate(name, widgets, value, storage) {
  const type = widgets[0]?.type;
  if (!types.has(type) || !widgets.every(widget => writable(widget, type))) {
    throw new Error(`字段不可填写：${name}`);
  }
  const expected = new Map();
  switch (type) {
    case 'text': {
      if (typeof value !== 'string' || /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/.test(value)) {
        throw new Error(`文本框需要有效的文字：${name}`);
      }
      value = value.replace(/\r\n?/g, '\n');
      for (const widget of widgets) {
        if ((!widget.multiline && value.includes('\n')) || (widget.charLimit && value.length > widget.charLimit)) {
          throw new Error(`文字不符合字段长度或行数：${name}`);
        }
        storage.setValue(widget.id, { value });
        expected.set(widget.id, value);
      }
      break;
    }
    case 'checkbox': {
      const exportValue = widgets[0].exportValues;
      if (typeof value !== 'boolean' || typeof exportValue !== 'string' || widgets.some(widget => widget.exportValues !== exportValue)) {
        throw new Error(`复选框需要 true 或 false 及一致的选中值：${name}`);
      }
      for (const widget of widgets) {
        storage.setValue(widget.id, { value });
        expected.set(widget.id, value ? exportValue : 'Off');
      }
      break;
    }
    case 'radiobutton': {
      if (typeof value !== 'string' || value === 'Off' || !widgets.some(widget => widget.exportValues === value)) {
        throw new Error(`单选按钮需要已有选项的 value：${name}`);
      }
      for (const widget of widgets) {
        storage.setValue(widget.id, { value: widget.exportValues === value });
        expected.set(widget.id, value);
      }
      break;
    }
    default: {
      const values = Array.isArray(value) ? value : [value];
      if (new Set(values).size !== values.length || widgets.some(widget =>
        (Array.isArray(value) && !widget.multipleSelection)
        || values.some(item => typeof item !== 'string' || !widget.items?.some(option => option.exportValue === item)))) {
        throw new Error(`请选择字段提供的 value：${name}`);
      }
      for (const widget of widgets) {
        // PDF.js writes choice indices in the source option order.
        const ordered = widget.items.filter(option => values.includes(option.exportValue)).map(option => option.exportValue);
        storage.setValue(widget.id, { value: widget.multipleSelection ? ordered : ordered[0] });
        expected.set(widget.id, [...values].sort());
      }
    }
  }
  return expected;
}

try {
  const chunks = [];
  for await (const bytes of process.stdin) chunks.push(bytes);
  const input = Buffer.concat(chunks);
  const newline = input.indexOf(10);
  if (newline < 0 || newline > 16 * 1024) throw new Error('PDF 表单请求格式无效');
  const fields = JSON.parse(input.toString('utf8', 0, newline));
  const direct = process.argv[1] === 'typed-actions';
  globalThis.DOMMatrix ??= class {};
  const { getDocument, PermissionFlag } = await import(new URL('pdf.mjs', assets));
  const open = data => getDocument({
    data, isEvalSupported: false, enableXfa: false, useWasm: false, useSystemFonts: false,
    disableFontFace: true, verbosity: 0,
    cMapUrl: fileURLToPath(new URL('cmaps/', assets)).replaceAll('\\', '/'),
    standardFontDataUrl: fileURLToPath(new URL('standard_fonts/', assets)).replaceAll('\\', '/'),
  }).promise;
  const source = await open(new Uint8Array(input.subarray(newline + 1)));
  const groups = new Map(Object.entries(await source.getFieldObjects() ?? {}).flatMap(([name, entries]) => {
    const widgets = entries.filter(entry => entry.type || !entry.kidIds?.length);
    return widgets.length ? [[name, widgets]] : [];
  }));
  if (!groups.size) throw new Error('原件没有可读取的 AcroForm 表单字段');
  const permissions = await source.getPermissions();
  const canFill = permissions === null || permissions.includes(PermissionFlag.FILL_INTERACTIVE_FORMS)
    || permissions.includes(PermissionFlag.MODIFY_ANNOTATIONS);
  if (fields === null) {
    const described = [...groups].map(([name, widgets]) => describe(name, widgets));
    process.stdout.write(JSON.stringify({ can_fill: canFill, fields: described }));
  } else {
    if (!canFill) throw new Error('PDF 权限不允许填写表单');
    const entries = Object.entries(fields);
    if (!entries.length) throw new Error('请提供需要填写的字段和值');
    const pages = new Map();
    for (const [name, input] of entries) {
      const widgets = groups.get(name);
      if (!widgets?.length) throw new Error(`找不到 PDF 字段：${name}`);
      const value = direct ? directValue(name, widgets, input) : input;
      const expected = populate(name, widgets, value, source.annotationStorage);
      for (const widget of widgets) {
        if (!pages.has(widget.page)) pages.set(widget.page, []);
        pages.get(widget.page).push({
          name, id: widget.id, expected: expected.get(widget.id),
          checkAppearance: direct && typeof value === 'string' && value.length > 0
            && (input.action === 'text' || widgets[0].type === 'combobox'),
        });
      }
    }
    const updated = await source.saveDocument();
    const reopened = await open(updated.slice());
    if (reopened.numPages !== source.numPages) throw new Error('填写后的 PDF 页数不一致');
    for (const [index, expected] of pages) {
      const annotations = new Map((await (await reopened.getPage(index + 1)).getAnnotations()).map(item => [item.id, item]));
      for (const entry of expected) {
        const widget = annotations.get(entry.id);
        const value = widget?.fieldValue;
        const normalized = Array.isArray(entry.expected)
          ? [...(Array.isArray(value) ? value : [value])].sort()
          : value;
        if (JSON.stringify(normalized) !== JSON.stringify(entry.expected)) {
          throw new Error(`保存后读回的字段值不一致：${entry.name}`);
        }
        if (entry.checkAppearance && !widget?.hasAppearance) {
          throw new Error(`保存后无法呈现字段「${entry.name}」的文字，请核对表单字体`);
        }
      }
    }
    await reopened.destroy();
    process.stdout.write(updated);
  }
  await source.destroy();
} catch (error) {
  console.error(`pdf-form: ${String(error?.message || error).replace(/[\r\n]+/g, ' ').slice(0, 400)}`);
  process.exitCode = 1;
}
