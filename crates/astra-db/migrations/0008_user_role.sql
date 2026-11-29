-- Roles and blocking, managed by the superadmin console (PRD 010).
-- role: 'user' or 'admin' (admins also come from ASTRA_ADMIN_DISCORD_IDS).
-- blocked_at: unix seconds when the account was blocked; NULL = active.
-- A blocked account cannot log in and its sessions are deleted.
ALTER TABLE users ADD COLUMN role TEXT NOT NULL DEFAULT 'user' CHECK (role IN ('user', 'admin'));
ALTER TABLE users ADD COLUMN blocked_at INTEGER;
