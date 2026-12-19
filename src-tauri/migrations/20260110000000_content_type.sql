ALTER TABLE mods ADD COLUMN content_type TEXT NOT NULL DEFAULT 'mod';

UPDATE mods SET content_type = 'mod' WHERE content_type IS NULL OR TRIM(content_type) = '';

CREATE INDEX IF NOT EXISTS mods_profile_type_idx ON mods(profile_id, content_type, project_id);
