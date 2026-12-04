CREATE TABLE call_gates (
    session_id TEXT NOT NULL,
    call TEXT NOT NULL,
    turn_seq INTEGER NOT NULL,
    record TEXT NOT NULL,
    gated_millis INTEGER NOT NULL,
    PRIMARY KEY (session_id, call),
    FOREIGN KEY (session_id, turn_seq) REFERENCES turns(session_id, turn_seq)
);
