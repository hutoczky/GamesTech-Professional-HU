CREATE TABLE IF NOT EXISTS accounts (
 id TEXT PRIMARY KEY NOT NULL,
 display_name TEXT NOT NULL,
 password_mac TEXT NOT NULL,
 recovery_mac TEXT,
 generation INTEGER NOT NULL DEFAULT 1,
 created_at INTEGER NOT NULL
);
--> statement-breakpoint
CREATE TABLE IF NOT EXISTS sessions (
 token_mac TEXT PRIMARY KEY NOT NULL,
 account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
 generation INTEGER NOT NULL,
 expires_at INTEGER NOT NULL
);
--> statement-breakpoint
CREATE INDEX IF NOT EXISTS sessions_expiry ON sessions(expires_at);
--> statement-breakpoint
CREATE INDEX IF NOT EXISTS sessions_account ON sessions(account_id);
--> statement-breakpoint
CREATE TABLE IF NOT EXISTS rate_limits (
 bucket TEXT PRIMARY KEY NOT NULL,
 window INTEGER NOT NULL,
 count INTEGER NOT NULL
);
--> statement-breakpoint
CREATE INDEX IF NOT EXISTS rate_expiry ON rate_limits(window);
--> statement-breakpoint
CREATE TABLE IF NOT EXISTS device_requests (
 device_mac TEXT PRIMARY KEY NOT NULL,
 user_mac TEXT NOT NULL UNIQUE,
 client_id TEXT NOT NULL,
 scope TEXT NOT NULL,
 sequence INTEGER NOT NULL,
 release_digest TEXT NOT NULL,
 expires_at INTEGER NOT NULL,
 next_poll_at INTEGER NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('pending','approved','denied','consumed')),
 account_id TEXT REFERENCES accounts(id) ON DELETE CASCADE,
 generation INTEGER,
 session_mac TEXT,
 access_mac TEXT UNIQUE,
 access_expires_at INTEGER,
 grant_used INTEGER NOT NULL DEFAULT 0 CHECK(grant_used IN (0,1))
);
--> statement-breakpoint
CREATE INDEX IF NOT EXISTS device_requests_expiry ON device_requests(expires_at);
