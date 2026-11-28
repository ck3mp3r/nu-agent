CREATE TABLE a2a_tasks (
    session_id TEXT NOT NULL,
    turn_seq INTEGER NOT NULL,
    record TEXT NOT NULL,
    PRIMARY KEY (session_id, turn_seq),
    FOREIGN KEY (session_id, turn_seq) REFERENCES turns(session_id, turn_seq)
);
