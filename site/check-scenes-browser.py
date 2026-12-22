"""Exercise the single-page gallery and check existing standalone routes in Edge."""

from io import BytesIO
from pathlib import Path
import re
import sys
from xml.etree import ElementTree
from zipfile import ZipFile

from playwright.sync_api import expect, sync_playwright


base = (sys.argv[1] if len(sys.argv) > 1 else 'http://localhost:4173').rstrip('/')
screens = Path(sys.argv[2]) if len(sys.argv) > 2 else None


with sync_playwright() as playwright, playwright.chromium.launch(
    channel='msedge', args=['--use-angle=swiftshader', '--enable-unsafe-swiftshader']
) as browser:
    for width in (390, 1440):
        page = browser.new_page(viewport={'width': width, 'height': 900}, reduced_motion='reduce')
        errors = []
        page.on('pageerror', lambda error: errors.append(str(error)))

        for home in ('/', '/en/'):
            assert page.goto(f'{base}{home}#scenarios').ok
            expect(page.locator('#scenarios .scenes dt')).to_have_count(6)
            expect(page.locator('#scenarios .scene-feature .scene-visual')).to_have_count(2)
            expect(page.locator('#scenarios .examples-intro a')).to_have_attribute('href', '/showcase/')
            thumbnails = page.locator('#scenarios .scene-visual img')
            expect(thumbnails).to_have_count(6)
            for thumbnail in thumbnails.all():
                thumbnail.scroll_into_view_if_needed()
                assert thumbnail.evaluate('''async image => {
                    await image.decode();
                    const {width, height} = image.getBoundingClientRect();
                    const frame = image.parentElement.getBoundingClientRect();
                    const intrinsicRatio = image.naturalWidth / image.naturalHeight;
                    return width > 0 && Math.abs(height - width / intrinsicRatio) < 1 &&
                        Math.abs(width - frame.width) < 1 && Math.abs(height - frame.height) < 1;
                }'''), (home, width, thumbnail.get_attribute('src'))
            assert page.evaluate('document.documentElement.scrollWidth === innerWidth'), (home, width)

            expect(page.locator('#optimizations #one-sentence, #optimizations #memory-bench')).to_have_count(2)
            finale = page.locator('#workspace')
            expect(finale.locator('.app-stage > span')).to_have_count(8)
            summary = finale.locator('summary')
            expect(summary).to_have_css('opacity', '1')
            expect(finale.locator('#start')).to_be_hidden()
            summary.press('Enter')
            expect(finale.locator('#start a[download]').first).to_be_visible()
            expect(finale.locator('#start a[download]')).to_have_count(3)

        assert page.goto(f'{base}/showcase/').ok
        assert page.locator('main > section').first.get_attribute('id') == 'film'
        expect(page.locator('#film-player')).to_be_in_viewport()
        expect(page.locator('#cases a')).to_have_count(6)
        deep_report = page.request.get(f'{base}/showcase/programming/analysis-tool-v1.html')
        assert deep_report.ok
        assert '<span class="badge">Mocon Analyze</span>' in deep_report.text()
        for slug in ('solar', 'pelican'):
            player = page.locator(f'#{slug} .program-player')
            canvas = player.frame_locator('iframe').locator('canvas')
            assert player.locator('iframe').get_attribute('src') is None
            player.locator('summary').click()
            expect(canvas).to_be_visible(timeout=15000)
            frame = player.frame_locator('iframe')
            frame.get_by_role('button', name='暂停', exact=True).click()
            expect(frame.get_by_role('button', name='继续', exact=True)).to_be_visible()
            player.locator('summary').click()
            expect(player.locator('iframe')).not_to_have_attribute('src', re.compile('.+'))
        assert page.evaluate('document.documentElement.scrollWidth === innerWidth'), ('showcase', width)

        guide = page.locator('#office .office-preview')
        guide.scroll_into_view_if_needed()
        expect(guide).to_have_attribute('data-rendered', '', timeout=20000)
        expect(guide.locator('.office-canvas')).to_contain_text('用 Mocon 跑通第一次跨设备接力')
        with page.expect_download() as docx:
            page.get_by_role('link', name='下载上手手册 DOCX').click()
        with ZipFile(docx.value.path()) as archive:
            assert 'Ollama' in archive.read('word/document.xml').decode()
            assert '家里的常开电脑' in archive.read('word/header1.xml').decode()

        for scene in ('office', 'calendar', 'studio', 'knowledge', 'programming', 'investing'):
            response = page.request.get(f'{base}/showcase/{scene}/')
            assert response.ok, scene
            assert '<h1' in response.text(), scene

        for scene in ('office', 'calendar', 'studio', 'knowledge', 'programming', 'investing'):
            if scene == 'programming':
                for slug in ("solar", "pelican", "snake"):
                    entry = page.locator(f'#{slug}')
                    download = entry.locator('a[download]')
                    file = page.request.get(download.evaluate('link => link.href'))
                    assert file.ok, slug
                    if slug == 'snake':
                        with ZipFile(BytesIO(file.body())) as project:
                            assert {'package.json', 'server.js', 'index.html'} <= set(project.namelist())
                        video = entry.locator('video')
                        video.evaluate('async video => {video.muted = true; await video.play();}')
                        assert video.evaluate('video => video.videoWidth > 0 && video.duration > 3')
                        video.evaluate('video => video.pause()')
                    else:
                        image = entry.locator('img')
                        image.scroll_into_view_if_needed()
                        page.wait_for_function('img => img.complete && img.naturalWidth > 0', arg=image.element_handle())
                        assert 'data:text/javascript;base64,' in file.text()
                with page.expect_download() as html:
                    page.locator('#research').get_by_role('link', name='下载离线 HTML').click()
                assert 'id="comparison"' in html.value.path().read_text(encoding='utf-8')
                preview = page.locator('#research iframe')
                preview.scroll_into_view_if_needed()
                report = preview.content_frame
                expect(report.locator('.hero h1')).to_be_visible()
                expect(report.locator('.stat-grid .stat-box')).to_have_count(4)
                report.get_by_role('link', name=re.compile('组间对比')).click()
                comparison = report.locator('#comparison')
                expect(comparison).to_be_in_viewport()
                assert comparison.evaluate('() => location.hash') == '#comparison'
                expect(comparison.locator('tbody tr')).to_have_count(4)
                for group, values in [('E2', ('13 → 18', '8.408 → 5.604')), ('E4', ('17 → 17', '7.489 → 4.705'))]:
                    row = comparison.get_by_role('row', name=re.compile(rf'^{group}\b'))
                    for value in values:
                        expect(row).to_contain_text(value)
                assert page.request.get(f'{base}/showcase/assets/interface-comparison-source.txt').ok

            if scene == 'investing':
                expect(page.locator('.invest-plot canvas')).to_be_visible()
                page.locator('#strategy-symbol').select_option('BTC-USD')
                page.locator('#strategy-window').fill('3')
                page.locator('#strategy').get_by_role('button', name='重新回测').click()
                expect(page.locator('#strategy-trades tr').first).to_be_visible()
                with page.expect_download() as trades:
                    page.locator('#strategy-export').click()
                csv = trades.value.path().read_text(encoding='utf-8-sig')
                assert csv.startswith('symbol,side,signal_date,trade_date,') and '\nBTC-USD,' in csv

            if scene == 'office':
                presentation = page.locator('#documents #presentation')
                slides = presentation.locator('.office-preview')
                slides.scroll_into_view_if_needed()
                expect(slides).to_have_attribute('data-rendered', '', timeout=20000)
                expect(slides.locator('.pptxv-slide-shell')).to_have_count(5)
                last_slide = slides.locator('.pptxv-slide-shell[data-slide-index="4"]')
                last_slide.scroll_into_view_if_needed()
                expect(last_slide.locator('.pptxv-slide-stage')).to_be_in_viewport()
                with page.expect_download() as pptx:
                    presentation.locator('a[download]').click()
                source = Path(__file__).resolve().parents[1] / 'docs/media/mocon-product-overview-zh-CN.pptx'
                assert pptx.value.path().read_bytes() == source.read_bytes()

                workbook = page.locator('#workbook .office-preview')
                workbook.scroll_into_view_if_needed()
                expect(workbook).to_have_attribute('data-rendered', '', timeout=20000)
                for value in ('Mocon 接力验收', '中断续跑', '通过项合计'):
                    expect(workbook.locator('.xlsxv-grid')).to_contain_text(value)
                with page.expect_download() as xlsx:
                    page.get_by_role('link', name='下载接力验收 XLSX').click()
                with ZipFile(xlsx.value.path()) as archive:
                    sheet = ElementTree.fromstring(archive.read('xl/worksheets/sheet1.xml'))
                    assert sheet.findtext(".//{*}c[@r='C11']/{*}f") == 'SUM(C5:C10)'
                    assert [sheet.findtext(f".//{{*}}c[@r='C{row}']/{{*}}v") for row in range(5, 11)] == list('111010')
                with page.expect_download() as template:
                    page.get_by_role('link', name='下载空白表格').click()
                with ZipFile(template.value.path()) as archive:
                    sheet = ElementTree.fromstring(archive.read('xl/worksheets/sheet1.xml'))
                    assert sheet.findtext(".//{*}c[@r='C11']/{*}f") == 'SUM(C5:C10)'
                    assert [sheet.findtext(f".//{{*}}c[@r='C{row}']/{{*}}v") for row in range(5, 11)] == list('000000')

                pdf = page.locator('#form .office-preview')
                pdf.scroll_into_view_if_needed()
                expect(pdf).to_have_attribute('data-rendered', '', timeout=20000)
                canvas = pdf.locator('.pdfv-preview canvas').first
                expect(canvas).to_be_visible()
                # The title is white text on the dark header. A visible canvas alone can miss all CJK glyphs.
                assert canvas.evaluate('''canvas => {
                    const pixels = canvas.getContext('2d').getImageData(
                        Math.floor(canvas.width * .075), Math.floor(canvas.height * .09),
                        Math.floor(canvas.width * .5), Math.floor(canvas.height * .043)).data;
                    let light = 0;
                    for (let i = 0; i < pixels.length; i += 4) {
                        if (pixels[i] > 175 && pixels[i + 1] > 175 && pixels[i + 2] > 175) light++;
                    }
                    return light > pixels.length / 200;
                }'''), 'PDF preview is missing its Chinese title'
                with page.expect_download() as form:
                    page.get_by_role('link', name='下载已填写 PDF').click()
                form_bytes = form.value.path().read_bytes()
                assert form_bytes.startswith(b'%PDF-')
                for value in (b'/V (Mocon Home Lab)', b'/V (Shared workspace)', b'/V (Ollama)', b'/V (mocon-backup/)'):
                    assert value in form_bytes
                assert b'/AS /Yes' in form_bytes

            if scene == 'calendar':
                timezone = page.get_by_label('显示时区')
                expect(page.locator('#agenda-heading')).to_contain_text('12月8日')
                timezone.select_option('America/Los_Angeles')
                expect(page.locator('#agenda-heading')).to_contain_text('12月7日')
                expect(page.locator('.agenda-hours time').first).to_have_text('17:30')
                with page.expect_download() as calendar:
                    page.get_by_role('link', name='下载家庭节点接入 ICS').click()
                event = calendar.value.path().read_text(encoding='utf-8')
                assert 'DTSTART:20261208T013000Z' in event
                assert 'SUMMARY:Mocon 家庭节点接入演练' in event

            if scene == 'studio':
                film = page.locator('#film-player')
                film.evaluate('video => { video.muted = true; }')
                page.locator('[data-film-time="23.6"]').click()
                page.wait_for_function('video => Math.abs(video.duration - 32) < 0.1 && video.currentTime >= 23.5 && !video.seeking && !video.paused && video.readyState >= 2',
                                       arg=film.element_handle(), timeout=12000)
                film.evaluate('video => video.pause()')
                page.locator('#grade-split').fill('28')
                assert page.locator('.grade-compare').evaluate("node => node.style.getPropertyValue('--split')") == '28%'
                expect(page.locator('#media-extraction track')).to_have_attribute('src', 'assets/tide-extracted.vtt')

            if scene == 'knowledge':
                library_preview = page.locator('#library iframe')
                library_preview.scroll_into_view_if_needed()
                library = library_preview.content_frame
                library.locator('#query').fill('LIBRARY-49')
                library.locator('#query').press('Enter')
                result = library.locator('#results a').first
                expect(result).to_contain_text('记录49.txt')
                result.click()
                expect(library.locator('.reader')).to_contain_text('LIBRARY-49')
                expect(library.locator('.reader .lines li[aria-current] .line-number')).to_have_text('2')
                video = page.locator('.ledger-video')
                video.evaluate('async node => { node.muted = true; await node.play(); }')
                assert video.evaluate('node => node.videoWidth > 0 && node.duration > 1')
                video.evaluate('node => node.pause()')

            assert not errors, (scene, width, errors)
            assert page.evaluate('document.documentElement.scrollWidth === innerWidth'), (scene, width)
        if screens:
            screens.mkdir(parents=True, exist_ok=True)
            page.evaluate('window.scrollTo(0, 0)')
            page.screenshot(path=str(screens / f'showcase-{width}.png'))
        page.close()

    motion = browser.new_page(viewport={'width': 390, 'height': 900}, reduced_motion='no-preference')
    assert motion.goto(base).ok
    finale = motion.locator('#workspace')
    expect(finale).to_have_attribute('data-celebration', 'waiting')
    expect(finale.locator('summary')).to_have_css('opacity', '0')
    motion.evaluate('scrollTo(0, document.body.scrollHeight)')
    expect(finale).to_have_attribute('data-celebration', 'played')
    expect(finale.locator('.confetti > i')).to_have_count(28)
    expect(finale.locator('summary')).to_have_css('opacity', '1')

print('Homepages and showcase scenes passed rendering and interaction checks at 390 and 1440 CSS pixels.')
