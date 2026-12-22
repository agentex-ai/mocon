"""Runtime acceptance for the generated Three.js scenes and Node game."""

from base64 import b64encode
import argparse
from contextlib import contextmanager
from hashlib import sha256
import io
import json
from math import dist, isclose
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
from time import sleep
from tempfile import TemporaryDirectory
from urllib.request import urlopen
from zipfile import ZipFile

from PIL import Image
from playwright.sync_api import Error, expect, sync_playwright


FILES = {
    'solar': ('index.html', 'scene.js'),
    'pelican': ('index.html', 'scene.js'),
    'snake': ('package.json', 'server.js', 'index.html'),
}
THREE = 'https://cdn.jsdelivr.net/npm/three@0.160.1/'
THREE_FILES = {'three': 'build/three.module.min.js', 'three/addons/controls/OrbitControls.js': 'examples/jsm/controls/OrbitControls.js'}
THREE_HASHES = {
    'three.module.min.js': '3e690ac7d180b0aadf0891bea39eec643e29e2d3e75c99b18689518665f69ba6',
    'OrbitControls.js': '7aa4372a5ec60b49988edde81014c7361740a57962d032003ca33301c1f4edd5',
    'LICENSE': '852e0e8699169bf9f6fdc6bda3e682d078dcbc738b5d33e74df594721bff271d',
}
ROOT = Path(__file__).resolve().parents[1]

HTML = '''页面界面中文，390px 宽仍可操作，包含 viewport。
只加载 Three.js 0.160.1 与同版 OrbitControls。将 importmap 的 three 映射到
https://cdn.jsdelivr.net/npm/three@0.160.1/build/three.module.min.js，
three/addons/controls/OrbitControls.js 映射到
https://cdn.jsdelivr.net/npm/three@0.160.1/examples/jsm/controls/OrbitControls.js。
权重、纹理、字体和其他素材不得依赖网络。宿主会把模块打包进单文件。WebGL 画布与 DOM 控件需要实际运行。
页面复用一个绘制循环。场景的观测函数 showcase() 只读取正常业务状态。'''

CASES = {
    'solar': {'tool': 'browser', 'contract': HTML + '''
控件 ID 是 body-select、body-info、speed、orbits、follow、pause，暂停按钮显示「继续」，总览按钮标签是「回到总览」。
十个天体，真实天文资料与展示尺度分离。火星资料包含 0.532、687 天、1.524 AU，月球 0.273、27.32 天、0.00257 AU。
地球与月球 mesh 直接挂在场景，月球和它的轨道线跟随地球世界坐标；动画暂停冻结全部相位。
相机跟随时每帧将目标的世界位置变化同时加到 camera.position 和 controls.target，切换目标时也平移相机，
保持相机到目标的距离，OrbitControls 依然负责拖动和缩放。点击天体使用 raycaster 和与下拉选择共用的函数。
提供 window.showcase()，返回 {earth:[x,y,z], moon:[x,y,z], moonOrbit:[x,y,z],
selected:中文名, target:[x,y,z], selectedPosition:[x,y,z], camera:[x,y,z], orbitsVisible:bool}。
选取偏斜初始相位、合适镜头与天体视觉半径，突出暖色发光太阳与清晰的轨道。'''},
    'pelican': {'tool': 'browser', 'contract': HTML + '''
海滨明亮侧视场景，真正看见两个竖直圆轮和长喙鹈鹕。自行车朝 +X，+Y 向上，轮的圆面是 XY，
用 Torus 默认旋转方向，辐条挂在以轮心为原点的轮组中，轮组绕 Z 转。光照采用 HemisphereLight 加暖色定向光。
喉囊和长宽鸟嘴伸向 +X，软白色颈和身体、黑色翼尖，青色车架、木栈栏和远处水面，视野足以看到整个车。
用动画时间算曲柄位置，两侧相差 π，踏板和蹼足用完全相同的坐标（足点高约 .045）。
两段圆柱腿用起止点中点、长度、Y 轴对齐于方向的 quaternion 更新。速度控件 ID speed，暂停 ID pause，显示「继续」。
提供标签为「回到侧视」的重置视角按钮。提供 window.showcase()，返回 {feet:[[x,y,z],[x,y,z]], pedals:[[x,y,z],[x,y,z]],
wheels:[angle1,angle2], camera:[x,y,z]}。坐标是相同世界空间，角度实际来自轮组。'''},
    'snake': {'tool': 'multiplayer', 'contract': '''
每个围栏使用文件名作为语言标签。Node.js 20 CommonJS 与固定 ws 8.20.0，
package.json 只含 start: node server.js 及 ws 依赖。HTTP 和 WebSocket 同端口，server.listen(Number(process.env.PORT)||3000)。
消息形状固定：客户端用 {type:'create'|'quick',name}、{type:'join',room,name}、{type:'ready'|'reset'}、
{type:'move',dir:'up'|'down'|'left'|'right'}、{type:'resume',token}、{type:'ping',t}。
服务端用 {type:'session',id,room,token}、{type:'state',room,phase,players,food,size}、
{type:'pong',t}、{type:'error',message}。size 为方形棋盘边长。food、body 都是 [x,y] 的数组，body 头部在索引 0。
服务端监听 connection 下的 message，模块级 Map 持有 rooms、token sessions，房间加入后保存不同玩家，给各连接返回其自己的身份。
服务端验证消息、名字、房间人数与指令；牌局状态仅广播给本房间，避免通过状态序列化 socket 或令牌。
游戏每 140ms 左右由服务端推进。至少 2 人共同准备才开始，首两名玩家从不同列起步，各自留出转向空间。8 人上限，支持快速匹配、食物生长、相撞、淘汰、结算、
方向键/WASD 控制、禁止反向、延迟与重开。断线保留本局身份，客户端重建连接后用 sessionStorage 恢复。
浏览器用 location.host 和 http/https 推导 ws/wss。列表文本用 textContent，状态信息显示房间和两名玩家。
DOM ID nickname、room-code、create、join、quick、ready、reset、ranking，画布清晰，输入和按钮标签中文。
提供 window.showcase()，返回 {id, room, phase, players:[{id,name,body:[[x,y],...],score,ready,alive,online,...}],ping}，
phase 是 lobby、playing 或 finished。宿主用两个独立浏览器连接，驱动真实按钮、键盘、结算、重连。源码无需外部资源。'''},
}

SCENE_INTERFACES = {
    'solar': """
scene.js 导出 bodies 和 build。bodies 为 10 行 [中文名,真实直径比,周期天,真实AU,展示轨道半径,展示球半径,颜色,初相]，
顺序太阳、水星、金星、地球、火星、木星、土星、天王星、海王星、月球。build(THREE,scene) 返回
{meshes,orbitLines,tick}。meshes 与 orbitLines 均与 bodies 同索引，太阳的轨道是 null。
tick(days) 设置绝对相位、各天体自转及月球轨道位置。地球和月球 mesh 直接挂 scene。
scene.js 构造星空、灯光、发光太阳和带环土星。index.html 可直接读 meshes[3]、meshes[9] 和 orbitLines[9]。
火星资料 0.532、687 天、1.524 AU，月球 0.273、27.32 天、0.00257 AU。天文数据与展示尺度分离。
""",
    'pelican': """
scene.js 导出 build(THREE,scene)，生成海滨、明亮灯光、鹈鹕和自行车，返回 {tick,feet,pedals,wheels}。
tick(t) 用绝对动画相位更新姿势，feet、pedals、wheels 各含两个 Three.js 对象，wheel 绕 Z 自转。
整个主体大致位于 x=-2–3、y=0–3、z=-1–1，建议初始相机看 (0.3,1.35,0)。
轮胎在 XY 面，用默认朝向的 Torus，辐条挂在轮组里。长喙与喉囊朝 +X，白身、深色翼尖、青色车架。
两个踏板的曲柄相位差为 π，蹼足高出对应踏板约 .045。每条腿分两段，用中点、长度和 Y 轴方向计算两段圆柱的变换。
index.html 负责控制可视角度、缩放、速度、暂停，并读取对象的世界坐标作为观测结果。
""",
}


def extract_source(slug, reply, expected=None):
    filenames = set(expected or FILES[slug])
    if filenames == {'index.html'} and slug != 'snake':
        pages = re.findall(r'<!doctype\s+html\b[\s\S]+?</html>', reply, re.I)
        if len(pages) == 1:
            return {'index.html': pages[0] + '\n'}
    else:
        blocks = re.findall(r'^```([^\n`]+)\n([\s\S]*?)^```\s*$', reply, re.M)
        files = {}
        for marker, body in blocks:
            name = marker.strip()
            if name in FILES[slug]:
                if name in files:
                    raise ValueError(f'文件重复出现。{name}')
                files[name] = body
            elif name == 'json' and body.lstrip().startswith('{'):
                files.setdefault('package.json', body)
            elif name in ('js', 'javascript'):
                if 'server.js' in filenames and 'createServer' in body:
                    files.setdefault('server.js', body)
                elif 'scene.js' in filenames and 'export function build' in body:
                    files.setdefault('scene.js', body)
            elif name == 'html' and '<canvas' in body:
                files.setdefault('index.html', body)
        if files.keys() == filenames:
            return files
    raise ValueError(f'请从头到尾提交完整源码。文件为 {", ".join(sorted(filenames))}。')


def bundle_three(source, scene=None):
    marker = re.search(r'(<script\s+type=["\']importmap["\']\s*>)([\s\S]*?)(</script>)', source)
    if not marker:
        raise ValueError('缺少可打包成离线 HTML 的 Three.js importmap。')
    imports = json.loads(marker[2]).get('imports', {})
    if imports.get('three') not in (THREE + THREE_FILES['three'], THREE + 'build/three.module.js'):
        raise ValueError('Three.js importmap 需指向 0.160.1 的官方模块。')
    controls = 'three/addons/controls/OrbitControls.js'
    if imports.get(controls) != THREE + THREE_FILES[controls] and imports.get('three/addons/') != THREE + 'examples/jsm/':
        raise ValueError('OrbitControls 必须来自相同 Three.js 版本。')
    cache = ROOT / 'target/showcase-three-assets'
    cache.mkdir(exist_ok=True)
    def dependency(path):
        file = cache / Path(path).name
        if not file.is_file():
            with urlopen(THREE + path, timeout=30) as response:
                content = response.read(1024 * 1024)
        else:
            content = file.read_bytes()
        if sha256(content).hexdigest() != THREE_HASHES[file.name]:
            raise RuntimeError(f'Three.js dependency failed integrity check: {file}')
        if not file.is_file():
            file.write_bytes(content)
        return content

    replacements = {
        name: 'data:text/javascript;base64,' + b64encode(dependency(path)).decode() for name, path in THREE_FILES.items()
    }
    if scene is not None:
        if not re.search(r'''from\s+["']mocon-scene["']''', source):
            raise ValueError('index.html 必须从 mocon-scene 导入 build。')
        replacements['mocon-scene'] = 'data:text/javascript;base64,' + b64encode(scene.encode()).decode()
    return source[:marker.start(2)] + json.dumps({'imports': replacements}) + source[marker.end(2):] + (
        '\n<!-- Three.js\n' + dependency('LICENSE').decode().replace('--', '–') + '\n-->\n'
    )


def poster(page, destination):
    image = Image.open(io.BytesIO(page.screenshot())).convert('RGB')
    image.save(destination, 'WEBP', quality=87)


def state(page):
    return page.evaluate('window.showcase()')


def scene_check(browser, slug, directory):
    url = (directory / 'index.html').resolve().as_uri()
    errors = []
    for width, height in ((960, 600), (390, 844)):
        with browser.new_context(offline=True, viewport={'width': width, 'height': height}) as context:
            page = context.new_page()
            page.set_default_timeout(4500)
            page.on('pageerror', lambda error: errors.append(str(error)))
            page.goto(url)
            try:
                expect(page.locator('canvas')).to_be_visible()
                page.wait_for_function('typeof window.showcase === "function"', timeout=4000)
            except (AssertionError, Error) as error:
                if errors:
                    raise RuntimeError(f'浏览器启动报错（{width}px）：{errors[0]}') from error
                raise
            expect(page.locator('#speed')).to_be_visible()
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth'), '390px 布局横向溢出。'
            if slug == 'solar':
                page.locator('#body-select').select_option(label='火星')
                expect(page.locator('#body-info')).to_contain_text('0.532')
                expect(page.locator('#body-info')).to_contain_text('687')
                expect(page.locator('#body-info')).to_contain_text('1.524')
                expect(page.locator('#body-select option')).to_have_count(10)
                page.locator('#follow').check()
                page.wait_for_function('''() => {
                    const s = showcase();
                    return s.selected === '火星' && Math.hypot(...s.target.map((v,i) => v-s.selectedPosition[i])) < .2;
                }''', timeout=3000)
                page.locator('#orbits').uncheck()
                assert not state(page)['orbitsVisible'], '轨道开关未隐藏轨道。'
                page.locator('#orbits').check()
                page.locator('#body-select').select_option(label='月球')
                expect(page.locator('#body-info')).to_contain_text('27.32')
                before = state(page)
                page.wait_for_function('''(before) => {
                    const s = showcase();
                    return Math.hypot(...s.moon.map((p,i) => p-s.earth[i]-before.moon[i]+before.earth[i])) > .03;
                }''', arg=before, timeout=3000)
                now = state(page)
                assert all(dist(s['moonOrbit'], s['earth']) < .05 for s in (before, now)), '月球轨道线未随地球移动。'
                assert dist(now['moon'], now['earth']) > .1 and isclose(
                    dist(now['moon'], now['earth']), dist(before['moon'], before['earth']), rel_tol=.01
                ), '月球应围绕地球，且地月距离在圆轨道中保持稳定。'
                assert dist(now['target'], now['selectedPosition']) < .2, '相机目标未跟随月球。'
                assert dist(now['camera'], now['selectedPosition']) > 2, '相机穿入选中天体。'
                page.get_by_role('button', name='回到总览').click()
                page.locator('#body-select').select_option(label='火星')
                box = page.locator('canvas').bounding_box()
                page.mouse.click(box['x'] + box['width'] / 2, box['y'] + box['height'] / 2)
                page.wait_for_function("showcase().selected === '太阳'", timeout=3000)
                expect(page.locator('#body-info')).to_contain_text('太阳')
            else:
                before = state(page)
                page.wait_for_function('(angle) => Math.abs(showcase().wheels[0] - angle) > .1', arg=before['wheels'][0], timeout=3000)
                now = state(page)
                assert abs(now['wheels'][1] - before['wheels'][1]) > .1, '后轮没有转动。'
                for sample in (before, now):
                    assert all(.005 < dist(foot, pedal) < .1 for foot, pedal in zip(sample['feet'], sample['pedals'], strict=True)), (
                        '两个足点都应始终贴合对应踏板。'
                    )
                    assert dist(*sample['pedals']) > .3, '两个踏板应位于曲柄两侧。'
                assert dist(before['pedals'][0], now['pedals'][0]) > .01, '车轮转动时，踏板也应改变位置。'
                crank_center = lambda sample: [sum(pair) / 2 for pair in zip(*sample['pedals'], strict=True)]
                assert dist(crank_center(before), crank_center(now)) < .03, '两侧踏板相差半圈，曲柄中心应保持稳定。'
            page.locator('#pause').click()
            expect(page.locator('#pause')).to_contain_text('继续')
            fields = ('moon', 'earth') if slug == 'solar' else ('pedals', 'feet', 'wheels')
            paused = state(page)
            page.wait_for_timeout(240)
            assert all(state(page)[key] == paused[key] for key in fields), '暂停后天体或骑行机构还在运动。'
            if width == 960:
                canvas = page.locator('canvas')
                box = canvas.bounding_box()
                x, y = box['x'] + box['width'] * .62, box['y'] + box['height'] * .54
                page.mouse.move(x, y)
                page.mouse.down()
                page.mouse.move(x + 76, y + 25, steps=5)
                page.mouse.up()
                page.wait_for_function('(camera) => showcase().camera.some((p,i) => Math.abs(p-camera[i]) > .05)',
                    arg=paused['camera'], timeout=3000)
                camera = state(page)['camera']
                page.mouse.wheel(0, -360)
                page.wait_for_function('(radius) => Math.abs(Math.hypot(...showcase().camera)-radius) > .1',
                    arg=dist(camera, [0, 0, 0]), timeout=3000)
            if width == 960:
                if slug == 'solar':
                    page.get_by_role('button', name='回到总览').click()
                    page.locator('#body-select').select_option(label='太阳')
                else:
                    page.get_by_role('button', name='回到侧视').click()
                page.locator('#pause').click()
                poster(page, directory / f'{slug}-preview.webp')
            assert not errors, errors
    return ['offline file URL', '390px and 960px layout', 'pause and resume', 'camera drag and zoom',
        'selection, lunar orbit and camera follow' if slug == 'solar' else 'two wheels and pedal contact']


@contextmanager
def game_server(directory):
    package = json.loads((directory / 'package.json').read_text(encoding='utf-8'))
    assert package.get('scripts') == {'start': 'node server.js'}, 'package.json 只需要 start: node server.js。'
    assert package.get('dependencies') == {'ws': '8.20.0'}, '唯一依赖应为固定版本 ws 8.20.0。'
    assert package.get('type', 'commonjs') == 'commonjs', '服务端应使用 CommonJS。'
    node_modules = directory / 'node_modules'
    node_modules.mkdir()
    ws = Path(os.getenv('MOCON_PROGRAMMING_WS_DIR', ROOT.parent / 'filens/node_modules/ws'))
    assert ws.is_dir(), '请设置 MOCON_PROGRAMMING_WS_DIR，指向已安装的 ws 8.20.0 目录。'
    assert json.loads((ws / 'package.json').read_text(encoding='utf-8'))['version'] == '8.20.0'
    shutil.copytree(ws, node_modules / 'ws')
    with socket.socket() as reserved:
        reserved.bind(('127.0.0.1', 0))
        port = reserved.getsockname()[1]
    # ponytail: the Node 20 test server only needs an HTTP listener on loopback.
    bootstrap = """const net = require('node:net');
const listen = net.Server.prototype.listen;
net.Server.prototype.listen = function(port, ...options) {
  if (Number(port) !== Number(process.env.PORT)) throw new Error('Unexpected listener during acceptance');
  return listen.call(this, port, '127.0.0.1', ...options.filter(x => typeof x === 'function'));
};
net.Socket.prototype.connect = function() { throw new Error('Outbound connections disabled during acceptance'); };
global.fetch = async () => { throw new Error('Outbound requests disabled during acceptance'); };
require('./server.js');"""
    log = directory / 'server.log'
    env = {key: os.environ[key] for key in ('PATH', 'SystemRoot', 'WINDIR') if key in os.environ}
    env['PORT'] = str(port)
    origin = f'http://127.0.0.1:{port}'
    with log.open('wb') as output, subprocess.Popen(
        ['node', '--experimental-permission', f'--allow-fs-read={directory}', '-e', bootstrap],
        cwd=directory, env=env, stdout=output, stderr=subprocess.STDOUT,
        creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0),
    ) as process:
        try:
            for _ in range(30):
                if process.poll() is not None:
                    break
                try:
                    with urlopen(origin, timeout=.4) as response:
                        if response.status == 200 and b'<canvas' in response.read():
                            yield origin
                            return
                except OSError:
                    sleep(.12)
            raise RuntimeError('Node 无法提供可运行的网页。' + log.read_text(encoding='utf-8', errors='replace')[-900:])
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=8)


def game_check(browser, directory):
    errors = []
    with game_server(directory) as origin:
        recording = browser.new_context(viewport={'width': 960, 'height': 640}, record_video_dir=str(directory), record_video_size={'width': 960, 'height': 640})
        peer = browser.new_context(viewport={'width': 960, 'height': 640})
        try:
            a, b = recording.new_page(), peer.new_page()
            for page, name in ((a, '青柠'), (b, '赤霞')):
                page.set_default_timeout(4500)
                page.on('pageerror', lambda error: errors.append(str(error)))
                page.route('**/*', lambda route: route.continue_() if route.request.url.startswith(origin + '/') else route.abort())
                page.goto(origin)
                page.locator('#nickname').fill(name)
            a.locator('#create').click()
            a.wait_for_function('window.showcase?.()?.room', timeout=3500)
            b.locator('#room-code').fill(state(a)['room'])
            b.locator('#join').click()
            for page in a, b:
                page.wait_for_function('window.showcase?.()?.players?.length === 2', timeout=3500)
            assert state(a)['id'] != state(b)['id'], '双端应有独立的玩家身份。'
            expect(a.locator('#ranking')).to_contain_text('赤霞')
            expect(b.locator('#ranking')).to_contain_text('青柠')
            a.wait_for_function('Number.isFinite(showcase().ping)', timeout=3500)
            a.locator('#ready').click()
            b.locator('#ready').click()
            for page in a, b:
                page.wait_for_function("showcase().phase === 'playing' && showcase().players.every(p => p.body.length)", timeout=3500)
            first_id, peer_id = state(a)['id'], state(b)['id']
            a.keyboard.press('ArrowDown')
            b.keyboard.press('w')
            direction = '''([id, dy]) => {
                const body = showcase().players.find(p => p.id === id)?.body || [];
                return body.length >= 2 && body[0][0] === body[1][0] && body[0][1] - body[1][1] === dy;
            }'''
            a.wait_for_function(direction, arg=[first_id, 1], timeout=2500)
            a.wait_for_function(direction, arg=[peer_id, -1], timeout=2500)
            now = state(a)
            a.keyboard.press('ArrowUp')
            a.wait_for_function('''([id, firstY]) => {
                const player = showcase().players.find(p => p.id === id);
                return player?.body[0]?.[1] >= firstY + 2;
            }''', arg=[first_id, next(p['body'][0][1] for p in now['players'] if p['id'] == first_id)], timeout=2000)
            poster(a, directory / 'snake-preview.webp')
            b.reload()
            b.wait_for_function('(id) => window.showcase?.()?.id === id', arg=peer_id, timeout=4500)
            assert state(b)['room'] == now['room'], '重连后应回到原房间。'
            a.wait_for_function("showcase().phase === 'finished'", timeout=15000)
            a.locator('#reset').click()
            b.wait_for_function("showcase().phase === 'lobby'", timeout=4000)
            c = peer.new_page()
            c.goto(origin)
            c.locator('#nickname').fill('橙风')
            c.locator('#quick').click()
            c.wait_for_function('(room) => showcase().room === room && showcase().players.length === 3',
                arg=now['room'], timeout=3500)
            assert not errors, errors
            a.wait_for_timeout(800)
            video = a.video
        except (AssertionError, Error) as error:
            if errors:
                raise RuntimeError(f'客户端报错：{errors[0]}') from error
            raise
        finally:
            peer.close()
            recording.close()
        video.save_as(directory / 'snake-match.webm')
    return ['two independent browser contexts', 'create and join by room code', 'quick match', 'live game state and ping',
        'keyboard movement and reversed-turn rejection', 'reconnect', 'round result and reset', 'live recording']


def verify(slug, directory):
    try:
        with sync_playwright() as playwright, playwright.chromium.launch(
            channel='msedge', args=['--use-angle=swiftshader', '--enable-unsafe-swiftshader']
        ) as browser:
            return game_check(browser, directory) if slug == 'snake' else scene_check(browser, slug, directory)
    except (Error, KeyError, TypeError) as error:
        raise RuntimeError(str(error)) from error


def main():
    parser = argparse.ArgumentParser(description='Recheck a published Mocon software deliverable.')
    parser.add_argument('case', choices=CASES)
    args = parser.parse_args()
    published = ROOT / 'site/public/showcase/programming'
    (ROOT / 'target').mkdir(exist_ok=True)
    with TemporaryDirectory(prefix='programming-check-', dir=ROOT / 'target') as folder:
        working = Path(folder)
        if args.case == 'snake':
            with ZipFile(published / 'snake.zip') as archive:
                for file in FILES['snake']:
                    (working / file).write_bytes(archive.read(file))
        else:
            shutil.copyfile(published / f'{args.case}.html', working / 'index.html')
        print(args.case, ', '.join(verify(args.case, working)))


if __name__ == '__main__':
    main()
