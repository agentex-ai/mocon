"""Check that the extracted subtitles play at the expected times in Edge."""

import sys

from playwright.sync_api import expect, sync_playwright


base = (sys.argv[1] if len(sys.argv) > 1 else 'http://localhost:4173').rstrip('/')

with sync_playwright() as playwright, playwright.chromium.launch(channel='msedge') as browser:
    for width in (390, 1440):
        page = browser.new_page(viewport={'width': width, 'height': 900}, reduced_motion='reduce')
        assert page.goto(f'{base}/showcase/#media-extraction').ok
        section = page.locator('#media-extraction')
        video = section.locator('video')
        expect(video).to_be_visible()
        video.evaluate('async node => { node.muted = true; await node.play(); }')
        assert video.evaluate('node => node.videoWidth === 1280 && Math.abs(node.duration - 4) < 0.1')
        track = video.locator('track')
        assert track.evaluate('node => node.track.mode') == 'showing'

        for caption in ('镜头掠过海岸礁石', '海浪在岩岸边铺开'):
            page.wait_for_function(
                "text => document.querySelector('#media-extraction track').track.activeCues?.[0]?.text === text",
                arg=caption,
                timeout=10000,
            )

        assert section.evaluate('node => node.getBoundingClientRect().right <= innerWidth')
        expect(section.get_by_role('link', name='下载 SRT 字幕')).to_have_attribute('download', '')
        expect(section.get_by_role('link', name='下载 PNG 截帧')).to_have_attribute('download', '')
        page.close()

print('Extracted subtitles played at both verified times on mobile and desktop widths.')
