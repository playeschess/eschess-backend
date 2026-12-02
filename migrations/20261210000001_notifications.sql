-- Notices for a player, shown in the app: "your deposit arrived", "your withdrawal was sent", and so on.
--
-- A row is written in the same transaction as the change it tells about, so a notice exists if and only if the change
-- happened, and never twice for one change (the places that write it run once per change). The API serves them and pushes
-- a new one over the WebSocket to every device the player has connected.
--
-- `kind` is a stable name the app switches on; `data` carries what it needs to draw the notice (ids and amounts, never
-- anything private to someone else). A notice is only ever read or marked read; none is edited or deleted here.

CREATE TABLE notifications (
    id         UUID PRIMARY KEY,
    user_id    UUID NOT NULL REFERENCES users (id),
    kind       TEXT NOT NULL CHECK (length(btrim(kind)) > 0),
    data       JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at    TIMESTAMPTZ
);

-- A player's list, newest first, and the count of what they have not read.
CREATE INDEX notifications_user ON notifications (user_id, created_at DESC, id DESC);
CREATE INDEX notifications_unread ON notifications (user_id) WHERE read_at IS NULL;
