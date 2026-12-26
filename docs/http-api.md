# HTTP API

Run the API with `cargo run`. It listens on `http://127.0.0.1:3000` by default.
Set `LEDGER_ADDR` to change the bind address. For automatic restart during
development, run `cargo watch -x run`.

All request bodies use JSON. Error responses have the shape
`{"error":"..."}` and use HTTP status codes 400, 404, 409, or 422.

## Routes

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/health` | Health check |
| POST | `/api/funds` | Create a fund |
| POST | `/api/funds/{fund_id}/adjustments` | Reconcile a fund balance |
| GET | `/api/funds/{fund_id}/trace` | Fund profile, ledger, and totals |
| POST | `/api/expenses` | Post an expense and debit funds |
| POST | `/api/expenses/{expense_id}/void` | Void an expense and reverse its allocations |
| POST | `/api/expenses/{expense_id}/revisions` | Replace an expense atomically |
| GET | `/api/items/trace?keyword=...` | Search posted item purchases |

Item trace supports optional `from_date` and `to_date` query parameters.

## Example requests

Create a fund:

```json
{
  "idempotency_key": "fund-2026-001",
  "name": "Kas Operasional",
  "source_type": "kas",
  "received_at": "2026-12-27",
  "initial_amount": 1000000,
  "allow_overdraft": false,
  "actor_id": 1
}
```

Post an expense:

```json
{
  "code": "NOTA-001",
  "idempotency_key": "expense-2026-001",
  "occurred_at": "2026-12-27 10:00:00",
  "merchant_name": "Toko",
  "items": [
    { "name": "Kertas A4", "qty": 2.5, "unit": "rim", "unit_price": 50000 }
  ],
  "allocations": [{ "fund_id": 1, "amount": 125000 }],
  "actor_id": 1
}
```

The current server stores data in memory. Data is reset when the process
restarts; persistent database integration is not configured yet.
