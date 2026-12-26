-- Initial MySQL-compatible schema for the finance ledger.

CREATE TABLE funds (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  idempotency_key VARCHAR(100) NULL UNIQUE,
  name VARCHAR(120) NOT NULL,
  source_type VARCHAR(50) NOT NULL,
  received_at DATE NOT NULL,
  initial_amount BIGINT NOT NULL,
  current_balance BIGINT NOT NULL,
  allow_overdraft BOOLEAN NOT NULL DEFAULT FALSE,
  status ENUM('active', 'depleted', 'closed') NOT NULL DEFAULT 'active',
  notes TEXT NULL,
  created_by BIGINT UNSIGNED NULL,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP
);

CREATE TABLE expenses (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  code VARCHAR(40) NOT NULL UNIQUE,
  idempotency_key VARCHAR(100) NULL UNIQUE,
  occurred_at DATETIME NOT NULL,
  merchant_name VARCHAR(150) NULL,
  total_amount BIGINT NOT NULL,
  status ENUM('posted', 'voided') NOT NULL DEFAULT 'posted',
  void_reason VARCHAR(255) NULL,
  voided_at DATETIME NULL,
  voided_by BIGINT UNSIGNED NULL,
  replaced_by_expense_id BIGINT UNSIGNED NULL,
  revision_of_expense_id BIGINT UNSIGNED NULL,
  receipt_url VARCHAR(255) NULL,
  notes TEXT NULL,
  created_by BIGINT UNSIGNED NULL,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT fk_expenses_replaced_by FOREIGN KEY (replaced_by_expense_id) REFERENCES expenses(id),
  CONSTRAINT fk_expenses_revision_of FOREIGN KEY (revision_of_expense_id) REFERENCES expenses(id)
);

CREATE TABLE expense_items (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  expense_id BIGINT UNSIGNED NOT NULL,
  item_name_snapshot VARCHAR(150) NOT NULL,
  qty DECIMAL(12,3) NOT NULL,
  unit VARCHAR(30) NOT NULL DEFAULT 'pcs',
  unit_price BIGINT NOT NULL,
  subtotal BIGINT NOT NULL,
  CONSTRAINT fk_items_expense FOREIGN KEY (expense_id) REFERENCES expenses(id) ON DELETE CASCADE
);

CREATE TABLE expense_fund_allocations (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  expense_id BIGINT UNSIGNED NOT NULL,
  fund_id BIGINT UNSIGNED NOT NULL,
  amount_used BIGINT NOT NULL,
  CONSTRAINT fk_alloc_expense FOREIGN KEY (expense_id) REFERENCES expenses(id) ON DELETE CASCADE,
  CONSTRAINT fk_alloc_fund FOREIGN KEY (fund_id) REFERENCES funds(id) ON DELETE RESTRICT
);

CREATE TABLE fund_ledgers (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  idempotency_key VARCHAR(120) NULL UNIQUE,
  fund_id BIGINT UNSIGNED NOT NULL,
  entry_type ENUM('credit', 'debit', 'reversal', 'adjustment') NOT NULL,
  amount BIGINT NOT NULL,
  balance_before BIGINT NOT NULL,
  balance_after BIGINT NOT NULL,
  ref_table VARCHAR(50) NOT NULL,
  ref_id BIGINT UNSIGNED NOT NULL,
  actor_id BIGINT UNSIGNED NULL,
  notes VARCHAR(255) NULL,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT fk_ledger_fund FOREIGN KEY (fund_id) REFERENCES funds(id) ON DELETE RESTRICT
);
