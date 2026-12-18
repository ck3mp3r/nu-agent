-- No build writes a `media` or an `opaque` row: both variants and the vocabulary
-- they alone used are gone, so the ten columns they alone filled are dead and
-- the two kind tokens name a row nothing produces. The read refuses every kind
-- this table does not admit, so a store written before that deletion may still
-- hold a row no build can read back.
--
-- Such a row is DROPPED, not refused. A refusal would fail this migration, and a
-- failed migration fails every open of the database: one unreadable row would
-- cost the user every other session of the store. The rebuild therefore carries
-- only the rows a kind still writes, and the read keeps refusing any kind the
-- CHECK below does not admit.

CREATE TABLE transcript_rebuilt (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    row_seq INTEGER NOT NULL,
    turn_seq INTEGER,
    kind TEXT NOT NULL CHECK (kind IN ('user', 'assistant', 'system', 'tool', 'compaction', 'reasoning')),
    content TEXT NOT NULL,
    tool_call_id TEXT,
    tool_name TEXT,
    tool_executed_name TEXT,
    tool_arguments TEXT,
    tool_result TEXT,
    tool_success INTEGER CHECK (tool_success IN (0, 1)),
    tool_status TEXT CHECK (tool_status IN ('success', 'failed', 'cancelled')),
    tool_error_kind TEXT,
    stamp_millis INTEGER,
    stamp_model TEXT,
    stamp_agent TEXT,
    reasoning_redacted INTEGER CHECK (reasoning_redacted IN (0, 1)),
    UNIQUE (session_id, row_seq)
);

INSERT INTO transcript_rebuilt (id, session_id, row_seq, turn_seq, kind, content, tool_call_id, tool_name, tool_executed_name, tool_arguments, tool_result, tool_success, tool_status, tool_error_kind, stamp_millis, stamp_model, stamp_agent, reasoning_redacted)
    SELECT id, session_id, row_seq, turn_seq, kind, content, tool_call_id, tool_name, tool_executed_name, tool_arguments, tool_result, tool_success, tool_status, tool_error_kind, stamp_millis, stamp_model, stamp_agent, reasoning_redacted
    FROM transcript
    WHERE kind IN ('user', 'assistant', 'system', 'tool', 'compaction', 'reasoning');

DROP TABLE transcript;

ALTER TABLE transcript_rebuilt RENAME TO transcript;
