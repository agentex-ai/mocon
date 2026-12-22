"""Generate the programming exhibits through Mocon and publish only verified files."""

import argparse
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
from tempfile import mkdtemp
from time import monotonic, sleep
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen
from zipfile import ZipFile, ZIP_DEFLATED

from programming_acceptance import CASES, FILES, SCENE_INTERFACES, bundle_three, extract_source, verify


SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
PUBLIC = SITE / 'public/showcase'
PROGRAMMING = PUBLIC / 'programming'
ENV_PREFIX = 'MOCON_PROGRAMMING_'
REPAIR = re.compile(r'^<<<<<<< ([a-z.]+)\r?\n([\s\S]*?)^=======\r?\n([\s\S]*?)^>>>>>>>[ \t]*$', re.M)


def environment(name):
    return os.getenv(ENV_PREFIX + name)


def request(url, token, payload=None):
    headers = {'Authorization': f'Bearer {token}'} if token else {}
    body = None
    if payload is not None:
        headers['Idempotency-Key'] = secrets.token_hex(16)
        headers['Content-Type'] = 'application/json'
        body = json.dumps(payload, ensure_ascii=False).encode()
    try:
        with urlopen(Request(url, body, headers), timeout=15) as response:
            return json.load(response)
    except HTTPError as error:
        raise RuntimeError(f'{error.code} from {url}: {error.read(500).decode(errors="replace")}') from None


@contextmanager
def edge(binary, workspace):
    home = workspace / 'mocon'
    home.mkdir(exist_ok=True)
    plugins = home / 'plugins'
    for name, instructions in (
        ('showcase-plan', '确认网页交付的运行入口和验收步骤。只输出指定的一行工具名。'),
        ('showcase-code', '编写完整可交付的项目源码。按请求标出文件名，围栏外无需解释。'),
    ):
        plugin = plugins / name
        plugin.mkdir(parents=True, exist_ok=True)
        (plugin / 'plugin.toml').write_text(
            f'version=1\nkind="prompt"\nreply_only=true\ntitle="{name}"\n'
            f'description="Mocon programming showcase"\ninstructions={json.dumps(instructions, ensure_ascii=False)}\n',
            encoding='utf-8',
        )

    providers = []
    routes = []
    models = {}
    for role in ('planner', 'coder'):
        base = environment(role.upper() + '_URL')
        model = environment(role.upper() + '_MODEL')
        if not base or not model:
            raise RuntimeError(f'Set {ENV_PREFIX}{role.upper()}_URL and {ENV_PREFIX}{role.upper()}_MODEL')
        key = ENV_PREFIX + role.upper() + '_KEY'
        providers.append(
            f'[providers.{role}]\nbase_url={json.dumps(base.rstrip("/"))}\n'
            + (f'api_key_env="{key}"\n' if os.getenv(key) else '')
        )
        routes.append(f'{role}=[{{provider="{role}",model={json.dumps(model)},tools=true}}]')
        models[role] = model
    if models['coder'] == models['planner']:
        raise RuntimeError('Configure distinct planning and coding models.')
    (home / 'models.toml').write_text(''.join(providers) + '\n[routes]\n' + '\n'.join(routes), encoding='utf-8')
    token = secrets.token_urlsafe(32)
    (home / 'edge.toml').write_text(
        'version=1\nlisten="127.0.0.1:0"\nbearer_token_env="MOCON_PROGRAMMING_EDGE_KEY"\n', encoding='utf-8'
    )
    env = os.environ | {'MOCON_HOME': str(home), 'MOCON_PROGRAMMING_EDGE_KEY': token}
    log = workspace / 'edge.log'
    with log.open('wb') as output, subprocess.Popen(
        [binary, '--edge'], cwd=workspace, env=env, stdout=output, stderr=subprocess.STDOUT,
        creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0),
    ) as process:
        try:
            for _ in range(80):
                match = re.search(r'http://127\.0\.0\.1:\d+', log.read_text(encoding='utf-8', errors='replace'))
                if match:
                    yield match[0] + '/v1/', token, models
                    return
                if process.poll() is not None:
                    break
                sleep(.25)
            raise RuntimeError(f'Mocon did not start. See {log}')
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=8)


def run(base, token, role, workflow, prompt, destination, attachments=()):
    started = monotonic()
    record = request(base + 'runs', token, {
        'prompt': prompt, 'model': role, 'workflow': workflow, 'attachments': list(attachments),
    })
    print(destination.name, role, record['id'], flush=True)
    while record['status'] not in ('complete', 'failed', 'stopped', 'waiting_input'):
        if monotonic() - started > 660:
            raise RuntimeError('Mocon did not return within 11 minutes.')
        sleep(2)
        record = request(base + 'runs/' + record['id'], token)
    destination.write_text(json.dumps(record, ensure_ascii=False, indent=2), encoding='utf-8')
    if record['status'] != 'complete':
        raise RuntimeError(record.get('error') or record['status'])
    return record


def deliver(directory, slug, models, plan, results, original, verification, publish):
    if slug == 'snake':
        name = 'snake.zip'
        with ZipFile(directory / name, 'w', ZIP_DEFLATED) as archive:
            for filename in FILES[slug]:
                archive.write(directory / filename, filename)
            archive.writestr('README.md', 'Node.js 20+\n\nRun npm install, then npm start. Open http://localhost:3000.\n')
    else:
        name = f'{slug}.html'
        (directory / name).write_bytes((directory / 'index.html').read_bytes())
    media = [directory / f'{slug}-preview.webp']
    if slug == 'snake':
        media.append(directory / 'snake-match.webm')
    record = {
        'case': slug, 'status': 'complete', 'planner': re.split(r'[/\\]', models['planner'])[-1].removesuffix('.gguf'),
        'planner_run': plan['id'],
        'coder': models['coder'], 'coder_runs': [record['id'] for record in results], 'prompt_sha256': sha256(original).hexdigest(),
        'checks': verification, 'artifact': name, 'sha256': sha256((directory / name).read_bytes()).hexdigest(),
        'media_sha256': {file.name: sha256(file.read_bytes()).hexdigest() for file in media},
    }
    run_file = directory / f'{slug}-run.json'
    run_file.write_text(json.dumps(record, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    if publish:
        for source in (directory / name, *media, run_file):
            target = (PROGRAMMING if source.suffix in ('.html', '.zip', '.json') else PUBLIC / 'assets') / source.name
            temporary = target.with_suffix(target.suffix + '.tmp')
            temporary.write_bytes(source.read_bytes())
            temporary.replace(target)
    return record


def revised_source(slug, reply, previous):
    edits = REPAIR.findall(reply)
    if not edits:
        return extract_source(slug, reply)
    files = previous.copy()
    for name, before, after in edits:
        if not before.strip() or name not in files or files[name].count(before) != 1:
            raise ValueError(f'Repair context must match exactly once in {name}.')
        files[name] = files[name].replace(before, after, 1)
    return files


def generate(base, token, models, slug, workspace, retries, publish):
    case = CASES[slug]
    directory = workspace / slug
    directory.mkdir(exist_ok=True)
    original = (PROGRAMMING / f'{slug}-prompt.txt').read_bytes()
    checkpoint = directory / 'checkpoint.json'
    saved = json.loads(checkpoint.read_text(encoding='utf-8')) if checkpoint.is_file() else {}
    prompt_hash = sha256(original).hexdigest()
    if saved and (saved['models'] != models or saved['prompt_sha256'] != prompt_hash):
        raise RuntimeError('Model or original prompt changed. Start a new workspace.')
    plan = saved.get('plan') or run(base, token, 'planner', 'showcase-plan',
        '选择验证工具。单文件 3D HTML → browser。多人 WebSocket 游戏 → multiplayer。'
        '只输出一个英文工具名。\n\n任务：' + original.decode()[:280], directory / 'plan.json')
    choice = re.match(r'^\W*(browser|multiplayer)\b', plan['reply'].strip(), re.I)
    tool = case['tool']
    if not choice or choice[1].lower() != tool:
        print(slug, 'using the known case verifier after ambiguous planner output:', repr(plan['reply'][:160]), flush=True)
    prompt = original.decode() + '\n\n' + case['contract']
    if slug in SCENE_INTERFACES:
        prompt += '\n程序按以下接口交付，可在打包时合成单文件。\n' + SCENE_INTERFACES[slug]
    previous = saved.get('sources', {})
    results = saved.get('runs', [])
    reason = saved.get('failure', '')

    def save_checkpoint(failure):
        state_file = checkpoint.with_suffix('.tmp')
        state_file.write_text(json.dumps({
            'models': models, 'prompt_sha256': prompt_hash, 'plan': {'id': plan['id'], 'reply': plan['reply']},
            'sources': previous, 'runs': results, 'failure': failure,
        }, ensure_ascii=False), encoding='utf-8')
        state_file.replace(checkpoint)

    first = 1 + max((int(path.name) for path in directory.iterdir() if path.is_dir() and path.name.isdecimal()), default=0)
    for number in range(first, first + retries + 1):
        attempt = directory / str(number)
        attempt.mkdir()
        repair = ''
        attachments = []
        if reason:
            repair = f'\n\n上次验收报错。\n{reason}'
            attachments = [{'name': name, 'text': body} for name, body in previous.items()]
            if attachments:
                repair += '\n上次源码随本轮附件提供。请先读取相关文件，再修复验收失败。'
            if previous.keys() == set(FILES[slug]):
                repair += (
                    '\n只修改导致失败的源码，输出一个或多个精确替换块。每段首行是 <<<<<<< 文件名，'
                    '接原文中唯一一段完整且逐字一致的行，再写 =======、替换后的行，最后另起一行写 >>>>>>>。'
                    '需要彻底重写时也可提交原格式的全部文件。'
                )
            else:
                repair += '\n重新提交完整文件。'
        try:
            if previous.keys() != set(FILES[slug]):
                if slug == 'snake':
                    parts = (
                        ('server', ('package.json', 'server.js'), '只实现服务端和依赖清单。'),
                        ('client', ('index.html',), '只实现可连接约定协议的 Canvas 客户端。'),
                    )
                else:
                    parts = (
                        ('scene', ('scene.js',), '只输出 scene.js 模块与约定的命名导出。此阶段不编写 HTML、控件、摄像机或动画循环。'),
                        ('page', ('index.html',), '只输出页面。用 import { build } from "mocon-scene"，太阳系还导入 bodies。不要重建几何或复制轨道计算。'),
                    )
                for part, filenames, instructions in parts:
                    if set(filenames) <= previous.keys():
                        continue
                    scope = prompt if part != 'scene' else (
                        original.decode() + '\n下列是宿主最终会装入离线 HTML 的 Three.js 模块契约。\n' + SCENE_INTERFACES[slug]
                    )
                    brief = (
                        scope + f'\n\n本次只输出 {", ".join(filenames)}。'
                        + instructions + '精简重复代码，单次输出约 1200 tokens。'
                    )
                    result = run(base, token, 'coder', 'showcase-code', brief + repair, attempt / f'{part}-run.json', attachments)
                    results.append({'id': result['id']})
                    files = extract_source(slug, result['reply'], filenames)
                    for filename, body in files.items():
                        if filename.endswith('.js'):
                            kind = 'module' if filename == 'scene.js' else 'commonjs'
                            syntax = subprocess.run(['node', '--check', f'--input-type={kind}'],
                                input=body.encode(), capture_output=True, timeout=10)
                            if syntax.returncode:
                                raise ValueError(syntax.stderr.decode(errors='replace')[:900])
                        (attempt / filename).write_bytes(body.encode())
                    previous.update(files)
                    save_checkpoint('')
            elif reason:
                result = run(base, token, 'coder', 'showcase-code', prompt + repair, attempt / 'run.json', attachments)
                results.append({'id': result['id']})
                previous = revised_source(slug, result['reply'], previous)
                save_checkpoint('')
            for filename, body in previous.items():
                (attempt / filename).write_bytes(body.encode())
            if tool == 'browser':
                (attempt / 'index.html').write_bytes(bundle_three(previous['index.html'], previous.get('scene.js')).encode())
            checks = verify(slug, attempt)
        except (AssertionError, RuntimeError, ValueError, URLError) as error:
            reason = str(error)[:1600]
            save_checkpoint(reason)
            (attempt / 'failure.txt').write_text(reason, encoding='utf-8')
            print(slug, 'failed', reason, flush=True)
        else:
            return deliver(attempt, slug, models, plan, results, original, checks, publish)
    raise RuntimeError(f'{slug}: {reason}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('cases', nargs='+', choices=list(CASES))
    parser.add_argument('--mocon', type=Path, default=ROOT / 'target/debug/mocon.exe')
    parser.add_argument('--retries', type=int, choices=range(4), default=1)
    parser.add_argument('--resume', type=Path, help='Reuse generated files and feedback from a prior workspace.')
    parser.add_argument('--publish', action='store_true', help='Copy verified results to the static site.')
    args = parser.parse_args()
    workspace = args.resume.resolve() if args.resume else Path(mkdtemp(prefix='programming-', dir=ROOT / 'target'))
    if workspace.parent != ROOT / 'target' or not workspace.name.startswith('programming-') or not workspace.is_dir():
        parser.error('--resume must name a programming workspace under target/')
    print(workspace, flush=True)
    failures = []
    with edge(args.mocon.resolve(), workspace) as (base, token, models):
        for slug in args.cases:
            try:
                print(json.dumps(generate(base, token, models, slug, workspace, args.retries, args.publish),
                    ensure_ascii=False), flush=True)
            except RuntimeError as error:
                failures.append(f'{slug}: {error}')
    if failures:
        raise SystemExit('\n'.join(failures))


if __name__ == '__main__':
    main()
