"""Run the model-free investment workflow through a temporary Mocon edge profile."""

from contextlib import contextmanager
import csv
import io
import json
import os
from pathlib import Path
import re
from secrets import token_urlsafe
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import Request, urlopen


root = Path(__file__).resolve().parents[2]
binary = Path(sys.argv[1] if len(sys.argv) > 1 else
              root / 'target/debug' / ('mocon.exe' if os.name == 'nt' else 'mocon')).resolve(strict=True)
prices = root / 'site/public/showcase/investing/april-2025.csv'
review = '复盘行情：从 2025-04-01 到 2025-04-30'
trend = '回测均线：AAPL，从 2025-04-01 到 2025-04-30，均线 5 期，单边成本 10 基点'


@contextmanager
def run_edge(home, secret):
    env = os.environ | {'MOCON_HOME': str(home), 'MOCON_INVESTMENT_TEST_TOKEN': secret}
    log = home / 'edge.log'
    with log.open('wb') as output, subprocess.Popen([binary, '--edge'], cwd=home, env=env,
            stdout=output, stderr=subprocess.STDOUT, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)) as process:
        try:
            deadline = monotonic() + 15
            while monotonic() < deadline:
                content = log.read_text(encoding='utf-8', errors='replace')
                if match := re.search(r'http://127\.0\.0\.1:\d+', content):
                    yield match[0] + '/v1/'
                    return
                assert process.poll() is None, content
                sleep(.1)
            raise TimeoutError(log.read_text(encoding='utf-8', errors='replace'))
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=10)


def request(base, secret, path, status=200, content=None, key=None):
    headers = {'Authorization': f'Bearer {secret}'}
    data = None
    if isinstance(content, bytes):
        headers['Content-Type'] = 'text/csv'
        data = content
    elif content is not None:
        headers.update({'Content-Type': 'application/json', 'Idempotency-Key': key})
        data = json.dumps(content, ensure_ascii=False).encode('utf-8')
    try:
        response = urlopen(Request(base + path, data=data, headers=headers), timeout=10)
    except HTTPError as error:
        response = error
    with response:
        body = response.read()
        assert response.status == status, (path, response.status, body)
        return body, response.headers


with TemporaryDirectory(prefix='mocon-investment-') as profile:
    home = Path(profile)
    plugin = home / 'plugins/investment-review'
    plugin.mkdir(parents=True)
    shutil.copyfile(root / 'plugins/investment-review/plugin.toml', plugin / 'plugin.toml')
    (home / 'edge.toml').write_text('version=1\nlisten="127.0.0.1:0"\nbearer_token_env="MOCON_INVESTMENT_TEST_TOKEN"\n', encoding='utf-8')
    secret = token_urlsafe(32)
    results = {}
    with run_edge(home, secret) as base:
        capabilities = json.loads(request(base, secret, 'capabilities')[0])
        assert not capabilities['models']
        error = json.loads(request(base, secret, 'runs', 400, {'prompt': review}, 'missing')[0])
        assert 'CSV' in error['error']
        for key, prompt, filenames in [('review', review, ['investment-review.csv']),
                                       ('trend', trend, ['investment-trades.csv', 'investment-equity.csv'])]:
            uploaded = json.loads(request(base, secret, 'uploads?' + urlencode({'name': prices.name}),
                                          201, prices.read_bytes())[0])
            content = {'prompt': prompt, 'attachments': [{'upload_id': uploaded['upload_id']}]}
            completed = json.loads(request(base, secret, 'runs', 202, content, key)[0])
            assert completed['status'] == 'complete' and not completed['model'] and completed['workflow'] == 'investment-review', completed
            assert [item['name'] for item in completed['artifacts']] == filenames
            repeated = json.loads(request(base, secret, 'runs', 200, content, key)[0])
            assert repeated['id'] == completed['id']
            for number, filename in enumerate(filenames, 1):
                path = f"runs/{completed['id']}/artifacts/{number}"
                csv_file, headers = request(base, secret, path)
                assert headers['Content-Type'].startswith('text/csv')
                assert filename in headers['Content-Disposition']
                results[filename] = path, csv_file

    rows = list(csv.DictReader(io.StringIO(results['investment-review.csv'][1].decode())))
    assert [(row['symbol'], row['dates'], row['price_change_percent']) for row in rows] == [
        ('AAPL', '21', '-4.79'), ('VOO', '21', '-1.17'), ('BTC-USD', '21', '10.58')]
    trades = list(csv.DictReader(io.StringIO(results['investment-trades.csv'][1].decode())))
    assert len(trades) == 3 and all(row['signal_date'] < row['trade_date'] for row in trades)
    assert trades[0]['trade_date'] == '2025-04-10' and trades[0]['price'] == '190.42'
    equity = list(csv.DictReader(io.StringIO(results['investment-equity.csv'][1].decode())))
    assert len(equity) == 21 and equity[-1]['strategy_equity'] == '10711.74'
    assert equity[0]['buy_hold_equity'] == '9990.01' and equity[-1]['buy_hold_equity'] == '9511.52'
    with run_edge(home, secret) as base:
        for path, csv_file in results.values():
            assert request(base, secret, path)[0] == csv_file

print('CSV upload and one instruction produced three downloads without a model. Retry and restart preserved the results.')
