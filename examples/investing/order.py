"""Natural-language limit orders for Alpaca paper and live accounts."""

from contextlib import closing
from decimal import Decimal, InvalidOperation, localcontext
from http.client import HTTPException
import json
import os
from pathlib import Path
import re
import sqlite3
import sys
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import HTTPRedirectHandler, Request, build_opener
from uuid import UUID, uuid4


PAPER = 'https://paper-api.alpaca.markets/v2'
LIVE = 'https://api.alpaca.markets/v2'
PREVIEW = re.compile(r'预览(模拟|实盘)限价(买入|卖出)\s*「([A-Z][A-Z0-9.]{0,11}(?:/USD)?)」\s*数量\s*([0-9]{1,12}(?:\.[0-9]{1,9})?)\s*限价\s*([0-9]{1,12}(?:\.[0-9]{1,9})?)')
ACTION = re.compile(r'(提交|查询|撤销)(模拟|实盘)订单\s*「(mocon-(?:live-)?[0-9a-f]{32})」')


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def broker_client(mode):
    endpoint, key_env, secret_env = (
        (LIVE, 'MOCON_ALPACA_LIVE_KEY_ID', 'MOCON_ALPACA_LIVE_SECRET_KEY') if mode == '实盘'
        else (PAPER, 'APCA_API_KEY_ID', 'APCA_API_SECRET_KEY')
    )
    key, secret = os.environ.get(key_env), os.environ.get(secret_env)
    if not key or not secret:
        raise ValueError(f'请在本机为 Alpaca {mode}账户配置 {key_env} 和 {secret_env}')
    headers = {'APCA-API-KEY-ID': key, 'APCA-API-SECRET-KEY': secret, 'Content-Type': 'application/json'}
    opener = build_opener(NoRedirect())

    def call(method, path, body=None):
        data = json.dumps(body).encode('utf-8') if body is not None else None
        try:
            with opener.open(Request(endpoint + path, data, headers, method=method), timeout=15) as response:
                content = response.read(65_537)
                if len(content) > 65_536:
                    raise ValueError(f'{mode}券商回执超出读取上限')
                return json.loads(content) if content else None
        except HTTPError as error:
            raise ValueError(f'{mode}券商返回 HTTP {error.code}') from error
        except (OSError, HTTPException, UnicodeError, json.JSONDecodeError) as error:
            raise ValueError(f'{mode}券商回执未确认，提交后可按原客户订单号查询') from error

    return call


def live_account(client):
    account = client('GET', '/account')
    try:
        return str(UUID(account['id']))
    except (ValueError, KeyError, TypeError, AttributeError) as error:
        raise ValueError('实盘券商未返回有效的账户 ID') from error


def execute(db, text, provider=None):
    db.execute('''CREATE TABLE IF NOT EXISTS paper_orders (
        order_id TEXT PRIMARY KEY, draft TEXT NOT NULL, attempted INTEGER NOT NULL DEFAULT 0
    )''')
    if preview := PREVIEW.fullmatch(text):
        mode, side, symbol, quantity, price = preview.groups()
        if Decimal(quantity) <= 0 or Decimal(price) <= 0:
            raise ValueError('数量与限价须大于零')
        account = live_account(provider or broker_client(mode)) if mode == '实盘' else None
        key = ('mocon-live-' if account else 'mocon-') + uuid4().hex
        draft = {'client_order_id': key, 'symbol': symbol, 'qty': quantity, 'limit_price': price,
                 'side': 'buy' if side == '买入' else 'sell', 'type': 'limit',
                 'time_in_force': 'gtc' if '/' in symbol else 'day'}
        with db:
            # ponytail: retain the existing ledger format; live drafts carry the bound account ID.
            saved = {**draft, 'mocon_account_id': account} if account else draft
            db.execute('INSERT INTO paper_orders (order_id, draft) VALUES (?, ?)', (key, json.dumps(saved)))
        with localcontext() as decimal_context:
            decimal_context.prec = 42
            notional = Decimal(quantity) * Decimal(price)
        return {**draft, 'environment': mode, 'account_id': account, 'status': 'preview',
                'limit_notional_usd': format(notional, 'f')}

    action = ACTION.fullmatch(text)
    if not action:
        raise ValueError('示例 预览模拟限价买入「AAPL」数量 1 限价 190')
    verb, mode, key = action.groups()
    if key.startswith('mocon-live-') != (mode == '实盘'):
        raise ValueError('订单编号与指令的交易环境不一致')
    record = db.execute('SELECT draft, attempted FROM paper_orders WHERE order_id = ?', (key,)).fetchone()
    if record is None:
        raise ValueError(f'请先预览该{mode}订单')
    if verb != '提交' and not record[1]:
        raise ValueError('该订单处于预览状态')
    draft = json.loads(record[0])
    provider = provider or broker_client(mode)
    if mode == '实盘' and live_account(provider) != draft.pop('mocon_account_id', None):
        raise ValueError('当前实盘账户与预览绑定的账户不一致')
    lookup = '/orders:by_client_order_id?' + urlencode({'client_order_id': key})

    def matching_receipt(receipt):
        try:
            UUID(receipt['id'])
            matches = (receipt['client_order_id'] == key and receipt['side'] == draft['side']
                       and receipt['symbol'].replace('/', '') == draft['symbol'].replace('/', '')
                       and receipt['type'] == draft['type'] and receipt['time_in_force'] == draft['time_in_force']
                       and Decimal(receipt['qty']) == Decimal(draft['qty'])
                       and Decimal(receipt['limit_price']) == Decimal(draft['limit_price'])
                       and isinstance(receipt['status'], str) and bool(receipt['status']))
        except (ValueError, KeyError, TypeError, AttributeError, InvalidOperation):
            matches = False
        if not matches:
            raise ValueError(f'{mode}券商的回执与已预览的订单不符，请按原编号查询')
        return receipt

    if verb == '提交':
        # Commit the submission claim before the request so a retry only reads the broker's ledger.
        with db:
            claimed = db.execute('UPDATE paper_orders SET attempted=1 WHERE order_id=? AND attempted=0', (key,)).rowcount
        receipt = matching_receipt(provider('POST', '/orders', draft) if claimed else provider('GET', lookup))
    else:
        receipt = matching_receipt(provider('GET', lookup))
    if verb == '撤销':
        order_id = str(UUID(receipt['id']))
        if receipt.get('status') not in {'filled', 'canceled', 'expired', 'rejected', 'pending_cancel'}:
            provider('DELETE', '/orders/' + order_id)
            receipt = matching_receipt(provider('GET', lookup))
    return {'environment': mode, **{field: receipt[field] for field in ('id', 'client_order_id', 'symbol', 'side',
            'status', 'qty', 'limit_price', 'filled_qty', 'filled_avg_price') if field in receipt}}


if __name__ == '__main__':
    try:
        ledger = Path(os.environ.get('MOCON_PAPER_ORDERS_DB', Path.home() / '.mocon' / 'paper-orders.sqlite3'))
        ledger.parent.mkdir(parents=True, exist_ok=True)
        with closing(sqlite3.connect(ledger)) as database:
            print(json.dumps(execute(database, ' '.join(sys.argv[1:]).strip()), ensure_ascii=False, indent=2))
    except (ValueError, KeyError, OSError, sqlite3.Error) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
