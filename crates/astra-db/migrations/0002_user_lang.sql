-- UI language chosen by the user ("id" or "en"). NULL = not chosen yet (default Indonesian).
ALTER TABLE users ADD COLUMN lang TEXT;
