from contextlib import closing
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import sqlite3
from unittest.mock import patch

from order import execute


def rejects(message, db, text, provider):
    try:
        execute(db, text, provider)
    except ValueError as error:
        assert message in str(error), error
    else:
        raise AssertionError(f'Unexpectedly accepted {text}')


with TemporaryDirectory() as directory:
    ledger = Path(directory) / 'orders.sqlite3'
    with closing(sqlite3.connect(ledger)) as db:
        draft = execute(db, '预览模拟限价买入「AAPL」数量 1 限价 190')
    key = draft['client_order_id']
    assert draft['limit_notional_usd'] == '190'
    calls = []
    receipt = {**draft, 'id': 'abcdef01-00bd-48ae-95f8-dffa8fe46413', 'status': 'new'}

    def fake(method, path, body=None):
        calls.append(method)
        if method == 'POST':
            assert body['client_order_id'] == key and body['limit_price'] == '190'
            raise ValueError('响应在券商受理后断开')
        if method == 'DELETE':
            assert path == '/orders/' + receipt['id']
            receipt['status'] = 'pending_cancel'
            return None
        assert path == '/orders:by_client_order_id?client_order_id=' + key
        return receipt.copy()

    with closing(sqlite3.connect(ledger)) as db:
        rejects('响应在券商受理后断开', db, f'提交模拟订单「{key}」', fake)
        assert execute(db, f'提交模拟订单「{key}」', fake)['status'] == 'new'
        assert execute(db, f'查询模拟订单「{key}」', fake)['id'] == receipt['id']
        assert execute(db, f'撤销模拟订单「{key}」', fake)['status'] == 'pending_cancel'
        assert execute(db, f'撤销模拟订单「{key}」', fake)['status'] == 'pending_cancel'
    assert calls.count('POST') == calls.count('DELETE') == 1, calls

    account_id = '27f35710-d6e0-461b-8254-cd264e40ccc9'
    current_account = account_id
    live_writes = []

    def live_http(request, timeout):
        assert timeout == 15
        assert request.full_url.startswith('https://api.alpaca.markets/v2/')
        assert request.get_header('Apca-api-key-id') == 'test-live-key'
        assert request.get_header('Apca-api-secret-key') == 'test-live-secret'
        if request.full_url.endswith('/account'):
            assert request.get_method() == 'GET'
            return io.BytesIO(json.dumps({'id': current_account}).encode())
        assert request.get_method() == 'POST' and request.full_url.endswith('/orders')
        order = json.loads(request.data)
        assert set(order) == {'client_order_id', 'symbol', 'qty', 'limit_price', 'side', 'type', 'time_in_force'}
        assert order['qty'] == '0.001' and order['limit_price'] == '40000' and order['time_in_force'] == 'gtc'
        live_writes.append(order)
        return io.BytesIO(json.dumps({**order, 'id': receipt['id'], 'status': 'new'}).encode())

    with patch.dict('os.environ', {'APCA_API_KEY_ID': 'test-paper-key', 'APCA_API_SECRET_KEY': 'test-paper-secret',
                                   'MOCON_ALPACA_LIVE_KEY_ID': 'test-live-key',
                                   'MOCON_ALPACA_LIVE_SECRET_KEY': 'test-live-secret'}), \
            patch('order.build_opener') as opener, closing(sqlite3.connect(ledger)) as db:
        opener.return_value.open.side_effect = live_http
        draft = execute(db, '预览实盘限价买入「BTC/USD」数量 0.001 限价 40000')
        live_key = draft['client_order_id']
        assert draft['account_id'] == account_id and draft['limit_notional_usd'] == '40.000'
        rejects('交易环境不一致', db, f'提交模拟订单「{live_key}」', None)
        rejects('交易环境不一致', db, f'提交实盘订单「{key}」', None)
        current_account = receipt['id']
        rejects('账户不一致', db, f'提交实盘订单「{live_key}」', None)
        assert not live_writes
        current_account = account_id
        assert execute(db, f'提交实盘订单「{live_key}」')['status'] == 'new'
    assert [order['client_order_id'] for order in live_writes] == [live_key]

print('Paper retry and cancellation were reconciled. Live routing, account binding and order submission passed with simulated HTTP receipts.')
