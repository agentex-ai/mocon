"""Check the home-node exhibit on a running site with Playwright and Edge."""

import sys

from playwright.sync_api import expect, sync_playwright


base = (sys.argv[1] if len(sys.argv) > 1 else 'http://localhost:4173').rstrip('/')
snapshot = 'document.querySelector("#mechanical canvas").toDataURL()'

with sync_playwright() as playwright, playwright.chromium.launch(
    channel='msedge', args=['--enable-unsafe-swiftshader']
) as browser:
    for width in (320, 1440):
        page = browser.new_page(viewport={'width': width, 'height': 900}, reduced_motion='reduce')
        requested = []
        page.on('request', lambda request: requested.append(request.url))
        assert page.goto(f'{base}/showcase/').ok
        assert not any(url.endswith('/mocon-home-node.glb') for url in requested)

        section = page.locator('#mechanical')
        section.scroll_into_view_if_needed()
        canvas = section.locator('canvas')
        expect(canvas).to_be_visible(timeout=15000)
        expect(section.locator('img')).to_be_hidden()
        assert any(url.endswith('/mocon-home-node.glb') for url in requested)
        assert section.evaluate('node => node.getBoundingClientRect().right <= innerWidth')

        box = canvas.bounding_box()
        page.mouse.move(box['x'] + box['width'] / 2, box['y'] + box['height'] / 2)
        assembled = page.evaluate(snapshot)
        page.mouse.down()
        page.mouse.move(box['x'] + box['width'] / 2 + 44, box['y'] + box['height'] / 2 + 24, steps=4)
        page.mouse.up()
        page.wait_for_function(f'initial => {snapshot} !== initial', arg=assembled)

        rotated = page.evaluate(snapshot)
        page.mouse.wheel(0, -100)
        page.wait_for_function(f'initial => {snapshot} !== initial', arg=rotated)

        section.get_by_role('button', name='复位').press('Enter')
        page.wait_for_function(f'initial => {snapshot} === initial', arg=assembled)

        explode = section.get_by_role('button', name='拆解视图')
        explode.press('Enter')
        expect(explode).to_have_attribute('aria-pressed', 'true')
        page.wait_for_function(f'initial => {snapshot} !== initial', arg=assembled)
        exploded = page.evaluate(snapshot)
        section.get_by_role('button', name='接口视角').press('Enter')
        expect(explode).to_have_attribute('aria-pressed', 'false')
        page.wait_for_function(f'initial => {snapshot} !== initial', arg=exploded)
        if width == 1440:
            with page.expect_download() as download:
                section.get_by_role('link', name='下载 STEP 装配体').click()
            with download.value.path().open('rb') as step:
                assert step.read(13) == b'ISO-10303-21;'
        page.close()

    page = browser.new_page()
    page.route('**/mocon-home-node.glb', lambda route: route.abort())
    assert page.goto(f'{base}/showcase/#mechanical').ok
    section = page.locator('#mechanical')
    expect(section.get_by_role('status')).to_contain_text('当前无法打开 3D 预览')
    expect(section.locator('img')).to_be_visible()
    assert section.locator('img').evaluate('image => image.naturalWidth > 0')
    page.close()

    page = browser.new_page(java_script_enabled=False)
    assert page.goto(f'{base}/showcase/#mechanical').ok
    expect(page.locator('#mechanical img')).to_be_visible()

print('GLB rendering, orbit, zoom, reset, exploded and I/O views, STEP download, and poster fallback passed.')
