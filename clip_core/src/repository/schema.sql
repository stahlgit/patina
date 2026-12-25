CREATE TABLE folders (
    id         BLOB PRIMARY KEY NOT NULL,
    parent_id  BLOB REFERENCES folders (id),
    name       TEXT NOT NULL,
    position   INTEGER NOT NULL,
    updated_at INTEGER NOT NULL, -- unix millis
    deleted    INTEGER NOT NULL
);

CREATE TABLE entries (
    id         BLOB PRIMARY KEY NOT NULL,
    folder_id  BLOB REFERENCES folders (id),
    label      TEXT,
    text       TEXT NOT NULL,
    updated_at INTEGER NOT NULL, -- unix millis
    deleted    INTEGER NOT NULL
);

CREATE INDEX entries_by_folder ON entries (folder_id);
